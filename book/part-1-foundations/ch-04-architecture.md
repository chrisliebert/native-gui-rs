# Chapter 4 — The Architecture: One Model, Four Desktop Lanes

![Chapter 4 Illustration](../media/ch04-1792459228775-14ae3eea.jpg)

> **When the Known Becomes the Doorway**  
> *A wanderer steps out through a high arched four-pane window toward a stormy parapet and distant castle tower, leaving behind a study where an enchanted mirror reflects not the room, but a sinister birch wood with glowing yellow eyes. The manuscripts on the desk warn of false reflections—mirrors that lie about what lies ahead—while a green oil lamp illuminates the threshold between safety and tempest.*
>
> **The Engineering Reality**  
> Cross-platform toolkits often present a "mirror that lies": an emulated canvas claiming identical look-and-feel across operating systems, only to stumble over system fonts, IME keyboards, and platform conventions. Native GUI divides its architecture into four distinct window panes: Win32, GTK4, Cocoa, and Mock. A single pure state model sits on the desk, crossing over cleanly into each host OS lane without emulation or illusion.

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
  widget-family projection $\pi_F(W)$.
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
        CORE["Shared app core - examples/common/*.rs"]
        GUI["Native entry points - gui_* examples"]
        MOCKX["Headless entry points - mock_* walkthroughs"]
    end

    subgraph API["Shared, backend-agnostic model - crates/native-gui-core (via the crates/native-gui facade)"]
        UI["Ui(B: Backend) - widget graph, callbacks, clipboard"]
        MODEL["WidgetKind / WidgetSpec / WidgetId / Color"]
        EVENTS["UiEvent + dispatch_events / run_until_closed"]
        MENUS["Menus - MenuId / MenuItemId"]
        LAYOUT["declarative.rs + owned layout"]
        STATE["state.rs - reactive signals (Signal(T))"]
    end

    SEAM{{"Backend trait - the only platform seam"}}

    subgraph BACKENDS["Backends - per-platform crates"]
        MOCKB["MockBackend - crates/native-gui-mock, always compiled, headless widget graph"]
        GTKB["GtkBackend - crates/native-gui-gtk, Linux + gtk-backend feature"]
        WINB["Win32Backend - crates/native-gui-win32, Windows + windows-backend feature"]
        COCOAB["MacosBackend - crates/native-gui-cocoa, macOS + cocoa-backend feature"]
        WEBB["WebBackend - crates/native-gui-web, wasm32-unknown-unknown target"]
    end

    subgraph NATIVE["Native toolkits"]
        GTK["GTK4 widgets"]
        WIN["Win32 controls"]
        NS["AppKit controls"]
        DOM["HTML5 DOM controls"]
    end

    GUI --> CORE
    MOCKX --> CORE
    CORE -->|"Ui::new(backend)"| UI
    UI --> MODEL
    UI --> EVENTS
    UI --> MENUS
    UI --> LAYOUT
    UI --> STATE
    UI -->|delegates every widget operation| SEAM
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
3. **Mock is a peer, not a stub.** It implements the same trait and is always
   compiled. When lanes disagree about semantics, the Mock behavior is the reference
   the others are measured against.

## The shared model, module by module

The workspace is a Cargo multi-crate layout. `crates/native-gui` is the facade applications
depend on — it re-exports `native-gui-core`, owns `App`/`AppFlow` and `prelude`, and selects a
backend. `crates/native-gui-core` holds the shared, backend-agnostic model. Each native
adapter is its own crate: `crates/native-gui-mock` (headless, plus the E2E driver),
`crates/native-gui-win32`, `crates/native-gui-gtk`, `crates/native-gui-cocoa`, and `crates/native-gui-web` (WebAssembly and HTML5 DOM). Applications and tools
live alongside in `apps/native-gui-builder`, `apps/native-gui-examples`, `tools/mcp`,
and `tools/size-probe`. Applications depend directly on `Native GUI`; there is no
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

### The re-entrancy isolation theorem

Operating system window procedures are historically re-entrant. On Win32, calling
`SetWindowTextW` can cause the operating system to synchronously execute the window
procedure (`WNDPROC`) on the current stack frame before returning. If an application
handler were invoked directly from that procedure, it would observe a partially
mutated `Ui` instance, violating Rust's aliasing XOR mutability guarantees (`&mut Ui`).

The architecture guarantees **re-entrancy isolation** through an event-staging boundary:

$$\forall e \in \text{NativeEvents}, \quad \text{Dispatch}(e) \cap \text{ActiveBorrow}(\text{Ui}) = \emptyset$$

1. **Native callbacks never invoke application closures directly.** Control procedures
   (`WNDPROC`, GTK signal closures) translate host notifications into normalized
   `UiEvent` values and append them to an internal FIFO queue (`VecDeque<UiEvent>`),
   returning control to the host operating system immediately.
2. **State mutation occurs exclusively during discrete drain phases.** Handlers execute
   only while `Ui` is in a quiescent, top-level event loop state.
3. **Invalidation safety.** If a handler mutates the widget graph (e.g.
   `ui.remove(widget_id)`), any pending `UiEvent` in the queue targeting that destroyed
   ID is dropped deterministically during dispatch, returning `GuiError::WidgetNotFound`
   rather than causing undefined behavior or dereferencing dead native handles.

## Compile-time configuration

The architecture has a second dimension: which code exists in a given build. Three
rules govern it.

[![Architecture: One Model, Four Desktop Lanes](../../docs/screenshots/blog/architecture-diagram.png)](../../docs/screenshots/blog/architecture-diagram.png)
*Figure 4.3: Compilation topology connecting the shared Ui model to native platform adapters (blog/architecture-diagram).*

**One native backend per build.** The facade crate exposes the backend features
(`gtk-backend`/`windows-backend`/`cocoa-backend`); each turns on the matching
per-platform crate (`crates/native-gui-gtk`, `crates/native-gui-win32`, `crates/native-gui-cocoa`), whose
platform dependencies are themselves target-gated in its own manifest. Enabling two
native features in one build is never valid. The Mock crate and the shared model are
always compiled, which is why the default build (`default = ["full"]`) still
produces a working library — one that runs headlessly. `full` does not enable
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

### Widget-family projection: $\pi_F(W)$

A full build compiles the whole widget vocabulary. A sliced build compiles the
subset selected by a feature set. Let $W$ be the 33 `WidgetKind` variants in a
full build, and let

$$F_8 = \{\text{widgets-text}, \text{widgets-choice}, \text{widgets-range},
\text{widgets-data}, \text{widgets-media}, \text{widgets-canvas},
\text{widgets-chrome}, \text{widgets-pickers}\}$$

be the eight widget-family features. Each feature selects a member set
$W_f \subseteq W$:

| Feature | Member kinds $W_f$ |
|---|---|
| `widgets-text` | `TextInput`, `TextArea`, `LinkLabel`, `RichText` |
| `widgets-choice` | `Checkbox`, `RadioButton`, `ComboBox` |
| `widgets-range` | `Slider`, `SpinBox`, `ProgressBar` |
| `widgets-data` | `ListView`, `TreeView`, `DataList`, `DataGrid` |
| `widgets-media` | `Image` |
| `widgets-canvas` | `Canvas`, `VulkanCanvas`, `MetalCanvas` |
| `widgets-chrome` | `Tabs`, `SplitPane`, `Toolbar` (plus the menu subsystem, which is not a `WidgetKind`) |
| `widgets-pickers` | `DatePicker`, `Calendar`, `FileChooserDialog`, `ColorDialog`, `FontDialog` |

The kinds outside every family are always compiled:

$$W_0 = W \setminus \bigcup_{f \in F_8} W_f
      = \{\text{Window}, \text{Container}, \text{Label}, \text{Button},
          \text{Separator}, \text{GroupBox}, \text{AlertDialog}\}.$$

For a selected feature set $F \subseteq F_8$, the projection is

$$\pi_F(W) = W_0 \cup \bigcup_{f \in F} W_f.$$

For a single kind, $\pi_F(k) = k$ when $k \in \pi_F(W)$; otherwise the kind is
not part of the build. `full` is the case $F = F_8$, where
$\pi_{F_8}(W) = W$. A no-default-features consumer that selects only
`widgets-media` gets
$\pi_{\{\text{widgets-media}\}}(W) = W_0 \cup \{\text{Image}\}$.

The table is the target partition from the lean plan; it is a design definition,
not a claim that every row is enforced today. In the repository as it stands,
only `widgets-media` has a non-empty `#[cfg]` gate: `Image` is gated in
`WidgetKind` and `ALL_KINDS`, in the `ImageSource`/`ImageFit` property rows, and
in each backend's match arms. The other seven feature names exist in the core,
facade, and backend manifests and forward correctly through the facade's weak
`?/` feature syntax, but their member sets are still empty, so enabling one does
not yet remove a kind. B-1023 owns the remaining seven families. `MetalCanvas`
joins the canvas family by the same GPU-surface rationale as `VulkanCanvas`; the
lean plan's table predates that kind.

#### Why the projection is closed-world sound

1. **Constructor closure.** `Ui::create` takes a `WidgetKind` value, and a
   `WidgetSpec` stores one. If $k \notin \pi_F(W)$, the variant does not exist in
   that build, so no well-typed program can construct a spec for $k$. This is the
   closed-world premise: the set of reachable kinds is fixed at compile time,
   not filtered at run time.
2. **Backend coverage.** The facade forwards each family to every selected
   backend with weak `?/` syntax, so a backend that is present sees the same
   feature as the core. With aligned features, each backend's `create_widget`
   match covers $\pi_F(W)$, and an arm for a kind outside the projection cannot
   be reached. Under a feature mismatch, a kind can exist in the model but be
   absent from a backend's arm set; the contract is that the compiled-out kind
   answers `GuiError::UnsupportedWidget(operation)` through the backend's
   catch-all, not a silent success or a panic. GTK4, Win32, and Web implement
   that refusal arm. Cocoa's
   `#[non_exhaustive]` fallback materializes a plain `NSView`, and Mock and TUI
   record the spec generically, so the runtime-refusal property is not yet
   universal across lanes; B-1023 is the row that closes the gap.
3. **Property closure.** `WidgetProperty::applicable_kinds` is feature-gated
   with the same condition. With `widgets-media` off, the
   `ImageSource`/`ImageFit` row is `&[]`, so `WidgetSpec::ensure_property` and
   the setters return `GuiError::UnsupportedWidget(operation)`. The
   guard-matrix test walks `ALL_KINDS` and asserts that every property accepts
   exactly its declared row and rejects everything else with the typed error, so
   the property table cannot silently drift from the projected inventory.
4. **Semver closure.** `WidgetKind` is `#[non_exhaustive]`. Downstream crates
   must already include a wildcard arm, so adding a kind in a minor release does
   not break their matches. Inside the defining crate, `non_exhaustive` does not
   relax exhaustiveness: every compiled-in variant must still be handled. The
   wildcard arm is therefore where the typed refusal lives, and it must not be a
   silent default.

The compile-time saving follows from the same operator. Dispatch is a `match`
over an enum value, not a lookup in a runtime registry: when a variant is absent,
its constructor expression, its match arm, and the native-control helpers
reachable only from that arm are not compiled. That is a type-level guarantee.
The number of bytes the linker then saves is an empirical measurement, so this
chapter does not quote one: `tools/size-probe` is the repository's measurement
instrument, and B-1023 records the measured result for each family.

## Summary

- The library is a shared, backend-agnostic model above one `Backend` trait — the
  seam — with five implementations: Mock (always compiled), Win32, GTK4, Cocoa, and Web (WebAssembly / HTML5 DOM).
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
- Builds contain exactly one native backend; Mock and the shared model are always
  present, which is what makes headless CI meaningful.
- Widget-family features project the `WidgetKind` universe to a compile-time
  subset; only `widgets-media` is gated today, while the remaining seven families
  are defined but still pending under B-1023.

## Try it

1. Open `crates/native-gui/src/lib.rs` and find the re-export block. Try to name, without looking, the
   module each of these comes from: `Routes`, `Theme`, `AccessibleRole`, `UiProxy`,
   `TreeItem`. (Chapter sources list them if you get stuck.)
2. In `crates/native-gui-core/src/ui.rs`, find the `Backend` trait and count the methods with default
   implementations. Categorize three of them into the three default flavors from
   Rule 3.
3. Search the repository for `#![cfg` or `#[cfg(target_os` in `examples/` — there
   should be none in application logic. Understanding *why* that search is expected
   to come up empty is the point of this chapter.

*Sources:* `crates/native-gui/src/lib.rs`, `crates/native-gui-core/src/ui.rs`, `crates/native-gui-core/src/widgets.rs`, `crates/native-gui-core/src/events.rs`,
`crates/native-gui/src/app.rs`, `crates/native-gui-web/src/lib.rs`, `crates/native-gui-gtk/src/lib.rs`,
`crates/native-gui-win32/src/lib.rs`, `crates/native-gui-cocoa/src/lib.rs`, `Cargo.toml`, `README.md` (layered architecture diagram),
`docs/guides/backend-development.md`, `docs/roadmaps/lean-integration-release-plan.md` (widget-family table),
`tools/size-probe/README.md`.

**Next:** [Chapter 5 — The Widget Model](ch-05-widget-model.md) →
