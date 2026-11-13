# Chapter 4 — The Architecture: One Model, Four Desktop Lanes

![Chapter 4 Illustration](../media/ch04-1792459228775-14ae3eea.jpg)

> **When the Known Becomes the Doorway**  
> *A wanderer steps out through a high arched four-pane window toward a stormy parapet and distant castle tower, leaving behind a study where an enchanted mirror reflects not the room, but a sinister birch wood with glowing yellow eyes. The manuscripts on the desk warn of false reflections—mirrors that lie about what lies ahead—while a green oil lamp illuminates the threshold between safety and tempest.*
>
> **The Engineering Reality**  
> The mirror in the study shows a forest that is not really outside; the window shows the real storm. Many cross-platform toolkits are mirrors: they paint a copy of each platform's controls and hope nobody notices the difference. Native GUI is built like the four-pane window instead. One shared model sits on the desk, and each pane — Win32, GTK4, Cocoa, and the headless Mock — looks out onto the real thing. This chapter maps the layers, the single trait that separates them, the path one click takes from the OS to your code, and what decides which code ends up in a build.

You can use this library for a long time without understanding its internals. But the
moment something behaves differently on one platform, or you contribute a widget, or
you debug an event that "didn't fire," the architecture is the map you need. This
chapter draws that map at full resolution: what the shared model owns, what each
backend owns, and the exact path an event travels from the operating system to your
handler.

**In this chapter:**

- The layered architecture, and which layer your code belongs to.
- The shared model module by module.
- The seam: what crosses the `Backend` trait and what never does.
- One click, traced end to end.
- Compile-time configuration: features, targets, one-backend-per-build, and the
  widget-family features that leave unused widgets out of a build.
- The contract's refusal rules — guards, defaults, and capability errors.

## Layers

The library is a Cargo multi-crate workspace: a backend-agnostic model crate and
thin native adapter crates, with one explicit trait between them. The `Native GUI` facade
crate re-exports the model and selects a backend, so an application depends on one
crate. The canonical diagram (kept in the repository's
`README.md`) looks like this:

```mermaid
flowchart TB
    subgraph APP["Applications and examples"]
        direction LR
        GUI["Native entry points<br/>gui_* examples"]
        MOCKX["Headless entry points<br/>mock_* walkthroughs"]
        CORE["Shared app core<br/>examples/common/*.rs"]
        GUI --> CORE
        MOCKX --> CORE
    end

    subgraph API["Shared, backend-agnostic model (crates/native-gui-core)"]
        direction TB
        UI["Ui(B: Backend) — widget graph, callbacks, clipboard"]
        subgraph APIMODELS["Core Components"]
            direction LR
            MODEL["WidgetKind / Spec / Color"]
            EVENTS["UiEvent / Event Loop"]
            MENUS["Menus / Declarative Layout"]
            STATE["Signals (Signal<T>)"]
        end
        UI --> APIMODELS
    end

    SEAM{{"Backend trait — the only platform seam"}}

    subgraph BACKENDS["Backends — per-platform crates"]
        direction LR
        MOCKB["MockBackend<br/>(crates/native-gui-mock)"]
        GTKB["GtkBackend<br/>(crates/native-gui-gtk)"]
        WINB["Win32Backend<br/>(crates/native-gui-win32)"]
        COCOAB["MacosBackend<br/>(crates/native-gui-cocoa)"]
        WEBB["WebBackend<br/>(crates/native-gui-web)"]
    end

    subgraph NATIVE["Native toolkits"]
        direction LR
        GTK["GTK4 widgets"]
        WIN["Win32 controls"]
        NS["AppKit controls"]
        DOM["HTML5 DOM controls"]
    end

    CORE -->|"Ui::new(backend)"| UI
    UI -->|delegates widget operations| SEAM
    SEAM --> MOCKB
    SEAM --> GTKB
    SEAM --> WINB
    SEAM --> COCOAB
    SEAM --> WEBB
    MOCKB -.-> NATIVE
    GTKB --> GTK
    WINB --> WIN
    COCOAB --> NS
    WEBB --> DOM
```

*Figure 4.1: The layered architecture. Your application depends only on the middle layers; the seam is the only place platform code exists.*

Three properties of this picture do most of the work:

1. **Your application code sits above the shared model and never below it.** An app
   written against `Ui<B>`, `WidgetKind`, and `UiEvent` compiles for every backend
   with zero conditional code.
2. **The seam is singular.** There is exactly one trait through which platform work
   flows. "Which layer does this behavior belong in?" almost always has a mechanical
   answer: if it is expressible in the shared model, it goes there and every lane
   inherits it.
3. **Mock is a peer, not a stub.** It implements the same trait and is compiled into
   every default build. When lanes disagree about semantics, the Mock behavior is the reference
   the others are measured against.

## The shared model, module by module

The workspace is a Cargo multi-crate layout. `crates/native-gui` is the facade applications
depend on — it re-exports `native-gui-core`, owns `App`/`AppFlow` and `prelude`, and selects a
backend. `crates/native-gui-core` holds the shared, backend-agnostic model. Each native
adapter is its own crate: `crates/native-gui-mock` (headless, plus the E2E driver),
`crates/native-gui-win32`, `crates/native-gui-gtk`, `crates/native-gui-cocoa`, `crates/native-gui-web` (WebAssembly and HTML5 DOM), and `crates/native-gui-tui` (terminal). Applications and tools
live alongside in `apps/native-gui-builder`, `apps/native-gui-examples`, `tools/mcp`,
and `tools/size-probe`. Applications depend directly on the `native-gui` crate; there is no
compatibility package.

Everything above the seam lives in the `native-gui-core` crate (`crates/native-gui-core/src/`), with
the facade's own modules in `crates/native-gui/src/`. The modules you will actually import:

| Module | What it owns |
|---|---|
| `crates/native-gui-core/src/widgets.rs` | `WidgetKind`, `WidgetSpec`, `WidgetId`, `Color`, `ContainerDirection`, `ImageFit`, `FileChooserMode`, `TreeItem`, `CanvasScene`/`CanvasPrimitive`/`CanvasSurface`, `DataGridModel` |
| `crates/native-gui-core/src/ui.rs` | `Ui<B>`, the `Backend` trait, widget lifecycle, setters, layout computation, clipboard, dialogs, loop runners, `LoopFlow` |
| `crates/native-gui-core/src/events.rs` | `UiEvent` — every normalized input and lifecycle event |
| `crates/native-gui-core/src/menus.rs` | `MenuId`, `MenuItemId` — menu identity across lanes |
| `crates/native-gui-core/src/error.rs` | `GuiError`, `GuiResult` |
| `crates/native-gui-core/src/declarative.rs` | Declarative layout tree mapped onto the owned layout engine |
| `crates/native-gui-core/src/state.rs` | `Signal<T>` — UI-thread reactive state with subscription |
| `crates/native-gui-core/src/routes.rs` | `Routes<M>` — typed event→message mapping |
| `crates/native-gui-core/src/bindings.rs` | `Bindings` — change-only widget writers (no idle churn) |
| `crates/native-gui-core/src/focus.rs` | Focus model: per-kind focusability defaults, tab order |
| `crates/native-gui-core/src/access.rs` | `AccessibilitySpec`, `AccessibleRole`, `AccessibleState` |
| `crates/native-gui-core/src/theme.rs` | `Theme`, `ThemeMode`, `ThemeOverride`, capability reporting |
| `crates/native-gui-core/src/artprov.rs` | Stock icon roles and the portable/native art providers |
| `crates/native-gui-core/src/async_ui.rs` | `UiProxy`, `TaskEvent`, bounded cross-thread commands |
| `crates/native-gui/src/app.rs` | `App`, `AppFlow`, `run` — the application bootstrap |
| `crates/native-gui-mock/src/e2e.rs` | Feature-gated in-process test driver with per-operation native/simulated capabilities |
| `crates/native-gui-core/src/properties.rs` | Typed property model for the advanced-controls program |
| `crates/native-gui-core/src/advanced.rs` | Feature-gated advanced families (PropertyGrid, et al.) |
| `crates/native-gui-core/src/i18n.rs` | Portable message catalog support |
| `crates/native-gui/src/prelude.rs` | The curated `use native_gui::prelude::*;` surface |

You do not need every module to build an app. You need `prelude` and the mental
model that the rest of this book provides.

## The seam

The `Backend` trait is long — it covers widget creation, every setter family, menus,
dialogs, clipboard, focus, theming, accessibility, canvases, event delivery, and
background-task wakeups. Its length is not incidental: it is the *complete* list of
things a platform must be able to do for an application built on this library to
run on it. Chapter 17 reads it method-group by method-group. For the architecture
chapter, four structural rules are what matter.

### Rule 1: every widget operation is a `WidgetSpec` crossing the seam

`Ui::create(kind, text)` builds a `WidgetSpec` — a plain data description of the
widget — stores it in the shared `widgets` map, and hands a reference to
`Backend::create_widget`. Every later mutation follows the same motion: validate the
spec, update the shared field, forward the call to the backend. Backends receive
*data*, never closures or shared model objects. This is why the seam stays
implementable on C-based toolkits with different object models: Win32 gets an
`HWND`, GTK gets a `GObject`, AppKit gets an `id` — all constructed from the same
`WidgetSpec`.

### Rule 2: events are normalized before your code sees them

Backends translate native input into `UiEvent` values and queue them. `Ui` drains the
queue in `wait_event`/`poll_event`/`dispatch_events` and layers policy on top before
your handler runs: background task commands are applied first (Chapter 15), and the
layout root is recomputed on window resizes when you registered one (Chapter 8). Your
handlers only ever see the normalized vocabulary — the same variant names on every
platform. Chapter 9 catalogs it.

### Rule 3: the contract is additive, via defaults

When a capability cannot be universal, the trait method gets a **default
implementation** rather than forcing every lane to fake it. Three flavors exist and
they are deliberate:

- **Delegate or ignore defaults.** `reparent` defaults to `add_child`; `wake_handle`
  defaults to `None` (queued background commands then apply at the next organic
  event); `set_clipboard_text` defaults to a no-op because `Ui` keeps an in-memory
  mirror so paste still works.
- **Capability-query defaults.** `theme_capabilities()` returns
  `ThemeCapabilities::none()`, `art_capabilities()` returns `ArtCapabilities::none()`
  — explicit "I can't" answers for questions, not errors.
- **Refusing defaults.** Anything that would change user-visible behavior if silently
  dropped — `set_focus`, `set_theme`, `set_close_guard`, `set_accessible_name`,
  `set_image_fit`, `set_file_chooser_mode`, advanced-control hosting — defaults to
  `GuiError::UnsupportedCapability(...)`. The lane must *prove* it can honor the
  operation or the caller is told it cannot.

### Rule 4: guards are explicit, failures are typed

`Ui::set_*` accessors check the widget kind before touching anything and return
`GuiError::UnsupportedWidget("...")` when the operation does not apply; backends
repeat the guard (defense in depth) and return the same error. `WidgetNotFound`
covers stale or invented ids; `InvalidParentChild` covers tree violations. Outside
documented default semantics, the project treats "returning `Ok` without doing
the work" as a bug class. Mock storage, native compilation, and native runtime
application require separate evidence.

## One click, end to end

The architecture becomes concrete when you trace a single interaction. The user
clicks a `Button`; an `App::update` handler increments a counter — the first app from
Chapter 3, at the level of the seam:

```mermaid
sequenceDiagram
    participant OS as Native Toolkit<br/>(HWND / GtkWidget)
    participant B as Backend
    participant U as Ui(B)
    participant A as Your App

    OS->>B: click notification (WM_COMMAND / clicked signal)
    B->>B: translate to UiEvent::Clicked { widget_id }
    B->>U: queued event
    U->>U: drain task commands (background work first)
    U->>U: layout-root recompute if resize was pending
    U->>U: focus bookkeeping + Ui::on_* callbacks
    U->>A: App::update(ui, event)
    A->>U: ui.set_text(label, "Count: 1")
    U->>U: validate spec, update field
    U->>B: Backend::set_text(widget_id, text)
    B->>OS: SetWindowTextW / gtk_label_set_text
```

*Figure 4.2: The life of one click. Note what the diagram does not contain: no serialization, no second runtime, and no platform names in the application layer.*

Two ordering contracts from that diagram are worth remembering; both are documented
behavior rather than implementation accidents:

- **Callbacks before your app handler.** Handlers registered with `Ui::on_*` run
  before `App::update`, so a callback can adjust state that `update` then observes.
- **Task commands before events.** Commands posted from background threads apply
  before the backend event that woke the loop, guaranteeing that worker results land
  before the user action that raced them.

### Why events wait in a queue

Window procedures on some platforms are *re-entrant*: they can be called again
before the previous call has finished. On Win32, for example, calling
`SetWindowTextW` can make Windows run your window's message handler (its window
procedure, `WNDPROC`) right away, on the same call stack, before `SetWindowTextW`
returns. If your app's handler ran from inside that nested call, it would see a `Ui`
that is halfway through an update — and Rust's rule that a value has either one
writer or many readers, never both at once, would be broken.

The library avoids that with a simple discipline: **native code only writes events
into a queue; your code only runs when the queue is drained.**

1. **Native callbacks never call your code directly.** Window procedures and GTK
   signal handlers turn the platform's notification into a `UiEvent`, push it onto
   a first-in, first-out queue (a `VecDeque<UiEvent>`), and return to the OS
   straight away.
2. **Your handlers run only at the top of the loop.** `Ui` hands events to callbacks
   and to `App::update` only from `wait_event`, `poll_event`, or `dispatch_events`,
   when no other borrow of `Ui` is active.
3. **Removed widgets fail safely, not silently.** If a handler removes a widget,
   an event for it that is already in the queue is still delivered — `Ui` does not
   filter the queue. Any setter you then call with that id returns
   `GuiError::WidgetNotFound` instead of touching a destroyed native control, so the
   worst case is a typed error you can ignore, never a dangling handle.

## Compile-time configuration

The architecture has a second dimension: which code exists in a given build. Three
rules govern it.

[![Architecture: One Model, Four Desktop Lanes](../../docs/screenshots/blog/architecture-diagram.png)](../../docs/screenshots/blog/architecture-diagram.png)
*Figure 4.3: Compilation topology connecting the shared Ui model to native platform adapters (blog/architecture-diagram).*

**One native backend per build.** The facade crate exposes the backend features
(`gtk-backend`/`windows-backend`/`cocoa-backend`); each turns on the matching
per-platform crate (`crates/native-gui-gtk`, `crates/native-gui-win32`, `crates/native-gui-cocoa`), whose
platform dependencies are themselves target-gated in its own manifest. Enabling two
native features in one build is never valid. The shared model is
always compiled, and the default build (`default = ["full"]`) also includes the Mock
crate, which is why a default build still produces a working library — one that runs
headlessly. (A lean `default-features = false` build can leave Mock out; the starter
template keeps it by asking for the `mock` feature.) `full` does not enable
Serde; serialization and JSON window-state persistence are opt-in through `serde`.

The separate `e2e` feature adds no native dependencies. Pair it with a backend
feature to use that adapter. GTK has initial click/type/check and live-readback
runtime evidence; Win32 button activation is compile-checked only. Unmapped
operations refuse explicitly rather than falling back to setters or simulated
events. Hardware input, capture, and dialog automation remain separate gates.

**Backends are optional crates, not vendored code.** `gtk4`, `windows`,
`objc2`/`objc2-foundation`/`objc2-app-kit`, `wasm-bindgen`/`web-sys` (for the Web backend), and `ash` (for the Vulkan demo) are
optional dependencies of their own adapter crates and are never pulled into a
default build. The default facade graph includes `native-gui-core` (with its owned zero-dependency layout engine) and `native-gui-mock`; `serde` and `serde_json` enter the graph only when you enable `serde`.
Your application pays for exactly the platform and optional integrations it targets.

**Application code is compiled once, conceptually.** The `App<B>` pattern means the
same source is compiled per target rather than rewritten per target. Where truly
platform-specific behavior is needed — say, a Vulkan surface handle — the shared
model exposes the difference as *data* (`VulkanCanvasHandle::Win32 { .. }` /
`::X11 { .. }` / `::Wayland { .. }` / `::Mock { .. }`) rather than forcing `#[cfg]`
into application code. This is a recurring design instinct you will see throughout
the library, and it is worth adopting in your own applications.

### Widget families: compiling only the widgets you use

A full build compiles the whole widget vocabulary: 34 `WidgetKind` variants. The
library also defines eight *widget-family* features so that a small app can, in
principle, leave out whole groups of widgets it never uses:

| Feature | Widget kinds in the family |
|---|---|
| `widgets-text` | `TextInput`, `TextArea`, `LinkLabel`, `RichText` |
| `widgets-choice` | `Checkbox`, `RadioButton`, `ComboBox` |
| `widgets-range` | `Slider`, `SpinBox`, `ProgressBar` |
| `widgets-data` | `ListView`, `TreeView`, `DataList`, `DataGrid` |
| `widgets-media` | `Image` |
| `widgets-canvas` | `Canvas`, `VulkanCanvas`, `MetalCanvas` |
| `widgets-chrome` | `Tabs`, `SplitPane`, `Toolbar` (plus the menu subsystem, which is not a `WidgetKind`) |
| `widgets-pickers` | `DatePicker`, `Calendar`, `FileChooserDialog`, `ColorDialog`, `FontDialog` |

Kinds outside every family — `Window`, `Container`, `Label`, `Button`, `Separator`,
`GroupBox`, `AlertDialog`, and `MultiSelect` — are always compiled. The rule is
simple: the widgets in a build are the always-on set plus the members of every
family you turned on. `full` (the default) turns them all on.

> **Honesty.** The table is the target design from the lean-integration plan, not a
> description of what is enforced today. Only two families actually remove code when
> they are switched off: `widgets-media` (`Image`) and `widgets-canvas` (`Canvas`,
> `VulkanCanvas`, `MetalCanvas`). Those kinds are gated in `WidgetKind`, in
> `ALL_KINDS`, in their property rows, and in each backend's match arms. The other six
> feature names exist and forward correctly through the facade, but turning one off
> does not yet remove anything. B-1023 tracks the rest and is currently frozen under
> the lean plan.

Why does leaving out a family actually shrink the program? Because widget creation
is a `match` on an enum, not a lookup in a runtime registry. If a variant does not
exist in a build, nothing can construct it, its match arms disappear, and the native
helper code reachable only from those arms is not compiled either. Four rules keep
that safe:

1. **You cannot create what is not there.** `Ui::create` takes a `WidgetKind`, so a
   kind that is compiled out cannot be named at all — the compiler stops you, not a
   runtime check.
2. **Backends follow the same features.** The facade forwards each family feature to
   every selected backend, so a present backend sees the same set as the core. If the
   features ever disagree, the contract is that a backend refuses an unknown kind
   with `GuiError::UnsupportedWidget(operation)` from its catch-all arm. GTK4, Win32,
   and Web do this today. Cocoa's catch-all creates a plain `NSView`, and Mock and
   TUI record the spec generically, so this refusal is not yet universal; B-1023
   covers that gap too.
3. **Property tables follow too.** With `widgets-media` off, the
   `ImageSource`/`ImageFit` properties apply to no kind, so their setters return
   `GuiError::UnsupportedWidget(operation)`. A guard-matrix test walks `ALL_KINDS`
   and checks that every property accepts exactly its declared kinds, so the table
   cannot quietly drift.
4. **Adding a kind is not a breaking change.** `WidgetKind` is `#[non_exhaustive]`,
   so code in other crates must already have a wildcard (`_ =>`) arm, and a new kind
   in a minor release does not break its `match`. Inside the library, every compiled
   variant must still be handled, so the wildcard arm is where the typed refusal
   lives — never a silent default.

How many bytes a family saves is a measurement, not a promise, so this chapter does
not quote one: `tools/size-probe` is the repository's measuring tool, and B-1023
records the results.

## Summary

- The library is a shared, backend-agnostic model above one `Backend` trait — the
  seam — with five implementations: Mock (in every default build), Win32, GTK4, Cocoa, and Web (WebAssembly / HTML5 DOM).
  A sixth, terminal (TUI) lane is in development ([Chapter 41](../part-3-backends/ch-41-wasm-and-tui.md)).
- Your application code depends only on the shared model; platform work exists only
  below the seam.
- Every widget operation crosses the seam as `WidgetSpec` data; every input returns
  as a normalized `UiEvent`.
- The contract stays additive through default implementations: delegate, answer
  capability queries, or refuse with `UnsupportedCapability` — never
  silently no-op.
- One click travels: toolkit → backend translation → `Ui` drain (tasks, layout,
  focus, callbacks) → `App::update` → setters → backend → toolkit.
- Builds contain at most one native backend; the shared model is always present and
  Mock is in every default build, which is what makes headless CI meaningful.
- Widget-family features can leave whole groups of widgets out of a build; today
  only `widgets-media` and `widgets-canvas` actually remove code, and the other six
  are defined but still pending under B-1023.

## Try it

1. Open `crates/native-gui/src/lib.rs` and find the re-export block. Try to name, without looking, the
   module each of these comes from: `Routes`, `Theme`, `AccessibleRole`, `UiProxy`,
   `TreeItem`. (Chapter sources list them if you get stuck.)
2. In `crates/native-gui-core/src/ui.rs`, find the `Backend` trait and count the methods with default
   implementations. Categorize three of them into the three default flavors from
   Rule 3.
3. Search `apps/native-gui-examples/examples/` for `#[cfg(target_os` and `#![cfg_attr`.
   You will find a handful. Sort each hit: is it about the *GUI* (which widget to
   build, how to lay it out), or about the *operating system itself* (reading
   `/proc` on Linux, file-system rules, telling the compiler which binaries need a
   native backend)? Almost all are the second kind; note any that are the first and
   ask whether the shared model could absorb them.

*Sources:* `crates/native-gui/src/lib.rs`, `crates/native-gui-core/src/ui.rs`, `crates/native-gui-core/src/widgets.rs`, `crates/native-gui-core/src/events.rs`,
`crates/native-gui/src/app.rs`, `crates/native-gui-web/src/lib.rs`, `crates/native-gui-gtk/src/lib.rs`,
`crates/native-gui-win32/src/lib.rs`, `crates/native-gui-cocoa/src/lib.rs`, `Cargo.toml`, `README.md` (layered architecture diagram),
`docs/guides/backend-development.md`, `docs/roadmaps/lean-integration-release-plan.md` (widget-family table),
`tools/size-probe/README.md`.

**Next:** [Chapter 5 — The Widget Model](ch-05-widget-model.md) →
