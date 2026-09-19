# Architecture Overview

`native-gui-rs` is a shared, backend-agnostic widget model that compiles down to genuine
native controls on each target, with one trait — the `Backend` seam — as the only place
platform code exists. This page is the deep reference: what the layers are, how the
modules depend on each other, what crosses the seam, how a call and an event travel, and
which code exists in a given build. It complements three documents rather than replacing
them:

- [`README.md` § Architecture](../../README.md) — the short canonical view, kept in sync
  with this page;
- [`book/part-1-foundations/ch-04-architecture.md`](../../book/part-1-foundations/ch-04-architecture.md)
  — the long-form chapter with the same architecture told as narrative;
- [`docs/backend-development.md`](../backend-development.md) — the contributor guide for
  implementing or extending a lane, with the per-backend internals.

> **Rendering note** — every figure on this page is a Mermaid diagram; it renders in the
> VS Code Markdown preview, on GitHub, and in any Mermaid-capable viewer. The prose under
> each figure is the source of truth if a viewer cannot render it.

> **Honesty note** — capability status here mirrors [`docs/testing-matrix.md`](../testing-matrix.md)
> and the [claim-to-evidence ledger](../claim-evidence-ledger.md): Win32 and GTK4 are the
> shipped desktop lanes, Cocoa is in development, and the Android/iOS hosts are planned
> v2+ work with their own lifecycle contract
> ([`docs/mobile-platform-five-year-plan.md`](../mobile-platform-five-year-plan.md)), not
> part of the current desktop matrix.

## 1. System shape

```mermaid
flowchart TB
    subgraph APP["Applications and examples"]
        CORE["Shared app core - examples/common/*.rs"]
        GUI["Native entry points - gui_* examples"]
        MOCKX["Headless entry points - mock_* walkthroughs"]
    end

    subgraph API["Shared, backend-agnostic model - src/"]
        UI["Ui&lt;B: Backend&gt; - widget graph, callbacks, clipboard"]
        MODEL["WidgetKind / WidgetSpec / WidgetId / Color"]
        EVENTS["UiEvent + dispatch_events / run_until_closed"]
        MENUS["Menus - MenuId / MenuItemId"]
        LAYOUT["declarative.rs + Taffy layout"]
        STATE["state.rs - reactive signals (Signal&lt;T&gt;)"]
    end

    SEAM{{"Backend trait - the only platform seam"}}

    subgraph BACKENDS["Backends - src/backend/"]
        MOCKB["MockBackend - always compiled, headless widget graph"]
        GTKB["GtkBackend - Linux + gtk-backend feature"]
        WINB["Win32Backend - Windows + windows-backend feature"]
        COCOAB["macos_cocoa - macOS + cocoa-backend, in development"]
    end

    subgraph NATIVE["Native toolkits"]
        GTK["GTK4 widgets"]
        WIN["Win32 controls"]
        NS["AppKit controls"]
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
    GTKB --> GTK
    WINB --> WIN
    COCOAB --> NS
```

*Figure 1 — The layered architecture (the canonical view, identical to `README.md`
§ Architecture and `book` Figure 4.1). Your application code depends only on the middle
layers; the seam is the only place platform code exists.*

Three properties of this picture do most of the work:

1. **Application code sits above the shared model and never below it.** An app written
   against `Ui<B>`, `WidgetKind`, and `UiEvent` compiles for every backend with zero
   conditional code; `#[cfg(target_os = ...)]` in application logic is a review flag.
2. **The seam is singular.** There is exactly one trait through which platform work
   flows, so "which layer does this behavior belong in?" has a mechanical answer: if it
   is expressible in the shared model, it goes there and every lane inherits it.
3. **Mock is a peer, not a stub.** It implements the same trait, is compiled on every
   target, and is the semantic reference the native lanes are measured against.

## 2. Modules and dependency rules

The imports in `src/` follow the layering strictly; this map is verified against the
`use crate::` statements in each module.

```mermaid
flowchart TB
    subgraph ENTRY["Bootstrap and authoring - optional layers above the model"]
        APP["app.rs - App, AppFlow, run - the only module that names concrete backends"]
        ROUTES["routes.rs - Routes, typed event to message mapping"]
        BIND["bindings.rs - Bindings, change-only widget writers"]
        DECL["declarative.rs - layout builders over Taffy"]
    end

    subgraph MODEL["Shared model - compiled on every target"]
        UI["ui.rs - Ui, the Backend trait, lifecycle, setters, loop runners"]
        TYPES["widgets.rs - WidgetKind, WidgetSpec, WidgetProperty, canvas types"]
        EVENTS["events.rs - UiEvent, the normalized vocabulary"]
        MENUS["menus.rs - MenuId, MenuItemId"]
        ERROR["error.rs - GuiError, GuiResult"]
        SUPPORT["feature support - access.rs, theme.rs, artprov.rs, focus.rs, pickers.rs, toolbar.rs, async_ui.rs, properties.rs"]
        FREE["dependency-free - state.rs, i18n.rs, displays.rs"]
    end

    subgraph LANES["Backends - src/backend/ - one native lane per build"]
        MOCKLANE["mock.rs - always compiled"]
        GTKLANE["linux_gtk.rs - Linux + gtk-backend"]
        WINLANE["windows_win32.rs - Windows + windows-backend"]
        COCOALANE["macos_cocoa.rs - macOS + cocoa-backend, in development"]
    end

    APP --> UI
    APP --> TYPES
    APP --> EVENTS
    ROUTES --> EVENTS
    BIND --> UI
    DECL --> UI
    UI --> TYPES
    UI --> EVENTS
    UI --> MENUS
    UI --> ERROR
    UI --> SUPPORT
    TYPES --> SUPPORT
    EVENTS --> SUPPORT
    LANES -->|"implements Backend from ui.rs"| UI
    LANES --> TYPES
    LANES --> EVENTS
    LANES --> ERROR
```

*Figure 2 — Module map. Arrows read "compiles against / imports": the manager
(`ui.rs`) sits at the centre, every backend imports the trait and the model, and nothing
below the seam imports an application layer.*

The rules the map encodes:

- **Dependencies point at `ui.rs` and the model, never outward.** Backends import
  `ui.rs` (the trait), `widgets.rs`, `events.rs`, `error.rs`, and the feature-support
  types — never `app.rs`, `routes.rs`, `bindings.rs`, `declarative.rs`, or another
  backend (verified: no `use crate::backend::` appears inside any backend module).
- **Only `app.rs` names concrete backends.** The bootstrap selects the compile-time
  backend behind `#[cfg]` gates and falls back to Mock when no native feature is
  enabled; every other library module stays backend-generic.
- **`state.rs`, `i18n.rs`, and `displays.rs` are dependency-free** within the crate —
  portable value types with no route to the seam.
- **The library never imports application code.** Examples consume the library; the
  library knows nothing about `examples/`.
- **Platform work lives below the seam.** If an example needs behavior the shared API
  cannot express, the fix is a model-level capability with Mock + native parity, then an
  API for the app — never `#[cfg]` in the example (see `AGENTS.md`).

## 3. The seam and its default flavors

The `Backend` trait covers widget creation, every setter family, menus, dialogs, the
clipboard, focus, theming, accessibility, canvases, display metrics, event delivery, and
background-task wakeups. Its length is not incidental: it is the complete list of things
a platform must be able to do for an application built on this library to run on it.
Every widget operation crosses the seam as `WidgetSpec` **data** — backends never
receive closures or shared model objects, which is why the same contract fits C-based
toolkits with three different object models.

Two structural rules govern the trait:

1. **Events are normalized before application code sees them.** Backends translate
   native input into `UiEvent` values; handlers only ever see the shared vocabulary —
   the same variant names on every platform.
2. **The contract is additive through defaults.** When a capability cannot be universal,
   the method gets a default implementation rather than forcing every lane to fake it.
   There are exactly three flavors of default, and choosing between them is a design
   decision, not an accident:

```mermaid
flowchart TD
    NEW["New Backend trait method"] --> Q1{"Can every lane honor it?"}
    Q1 -->|"yes"| REQ["Required method - no default"]
    Q1 -->|"no"| Q2{"Is it a capability question?"}
    Q2 -->|"yes"| CAPQ["Capability-query default - answer none honestly"]
    Q2 -->|"no"| Q3{"Can it degrade without changing user-visible behavior?"}
    Q3 -->|"yes"| SOFT["Delegate or ignore default"]
    Q3 -->|"no"| REF["Refusing default - typed UnsupportedCapability error"]
```

*Figure 3 — How to choose a trait default. A silent no-op is never an option: if the
operation would change user-visible behavior when dropped, the default must refuse with
a typed error.*

| Flavor | Chosen when | Verified examples in `src/ui.rs` |
|---|---|---|
| **Required** (no default) | Every lane can and must implement it | `create_widget`, `add_child`, `set_text`, `set_value`, `set_selected_index`, `show`, `hide`, `remove`, `poll_event`, `wait_event` |
| **Delegate or ignore** | A graceful degradation exists that the user cannot observe | `reparent` delegates to `add_child`; `wake_handle` returns `None` (queued commands apply at the next organic event); `set_clipboard_text` is a no-op because `Ui` keeps an in-memory mirror; `natural_size` returns `None` |
| **Capability query** | The question itself can be answered honestly with "none" | `theme_capabilities`, `art_capabilities`, `display_capabilities` return `none()`; `system_theme_mode` returns `None` |
| **Refusing** | Silent success would lie to the user | `set_focus`, `set_focusable`, `set_theme`, `set_theme_override`, `set_accessible_name`, `set_accessible_description`, `set_image_fit`, `set_file_chooser_mode`, `set_close_guard`, `native_stock_icon`, `displays`, `host_advanced_control` |

## 4. Guards and the typed-error contract

A setter is only half a contract; the other half is what happens when the request does
not apply. Every `Ui::set_*` accessor validates before it touches anything, and the
backend repeats the guard when the call is forwarded — defense in depth, so neither
layer can silently drift.

```mermaid
flowchart TD
    A["App calls a Ui setter"] --> B{"WidgetSpec found?"}
    B -->|"no"| C["GuiError::WidgetNotFound"]
    B -->|"yes"| D{"WidgetProperty::supports - the shared applicability table"}
    D -->|"no"| E["GuiError::UnsupportedWidget"]
    D -->|"yes"| F["Update the shared WidgetSpec field"]
    F --> G["Forward to Backend::set_*"]
    G --> H{"Backend repeats the guard - defense in depth"}
    H -->|"mismatch"| I["GuiError::UnsupportedWidget"]
    H -->|"ok"| J["Native control updated - Ok(())"]
```

*Figure 4 — Call anatomy for a single setter. The applicability table in `src/widgets.rs`
(`WidgetProperty`, B-380) is the single source of truth; the `Ui` guard and every backend
guard (Mock, Win32, GTK via B-388, Cocoa via B-387) ask the same table, and a
table-driven test asserts the guard matrix over every property × kind pair.*

The error vocabulary is small and typed, and each variant has a distinct caller action:

| Variant | Meaning | Caller action |
|---|---|---|
| `WidgetNotFound(u64)` | Stale or invented widget id | Fix the id; check the widget was not removed |
| `InvalidParentChild { parent, child }` | Tree violation (cycles, invalid parent kind) | Fix the relationship |
| `UnsupportedWidget(&str)` | Operation does not apply to this widget kind | Check the kind-applicability row |
| `UnsupportedCapability(String)` | Lane does not implement the capability yet | Degrade gracefully, or gate on the capability query |
| `Backend(String)` | Lane-level failure (native call failed) | Surface to the user; it is not a programming error |

Returning `Ok` without doing the work is treated as a defect class, not a shortcut —
B-119 ("stored scenes without paint paths lied") and the guard-matrix test exist to keep
that true.

## 5. Lifecycle

Widgets move through a small set of states owned entirely by `Ui`; backends see only the
transitions. Creation builds the shared `WidgetSpec` **and** the native control; the
layout node dies with the widget.

```mermaid
stateDiagram-v2
    [*] --> Created : Ui::create - spec stored, native control built
    Created --> Attached : Ui::attach - tree link plus backend.add_child
    Attached --> Visible : Ui::show
    Visible --> Hidden : Ui::hide
    Hidden --> Visible : Ui::show
    Created --> Removed : Ui::remove
    Attached --> Removed : Ui::remove
    Visible --> Removed : Ui::remove - descendants removed first
    Hidden --> Removed : Ui::remove
    Removed --> [*]
```

*Figure 5 — Widget lifecycle. `remove` is recursive: descendants are removed before
their parent, the `WidgetSpec` and its Taffy node are dropped, and focus bookkeeping is
cleared. `reparent` validates self-parenting and ancestor cycles before forwarding.*

Windows have one extra negotiation: a guarded window turns an OS close request into an
event instead of closing, which is how "you have unsaved changes" flows stay honest.

```mermaid
stateDiagram-v2
    [*] --> Open : Ui::create(Window) then Ui::show
    Open --> CloseRequested : OS close while set_close_guard(true)
    CloseRequested --> Open : app keeps the window open
    CloseRequested --> Closed : app lifts the guard, then removes the window
    Open --> Closed : OS close with no guard
    Closed --> [*]
```

*Figure 6 — The close-guard negotiation (PA-101f). While guarded, the X button, Alt+F4,
and the system menu emit `UiEvent::CloseRequested` and the window stays open; the app
approves a close by lifting the guard and removing the window.*

## 6. Concurrency and event ordering

There is deliberately no async runtime in the library. Background threads never touch
`Ui`, never borrow widgets, and never hold a `Signal`; they hold a `UiProxy` — a `Send`,
bounded, FIFO handle — and post `TaskCommand` values. The UI thread drains that queue
inside its event functions and applies every mutation through the same setter paths a
direct call would use.

```mermaid
flowchart TB
    subgraph WORKER["Worker thread"]
        W1["App work - no Ui access, no widget borrows"]
        W2["UiProxy - Send clone, bounded FIFO queue"]
        W1 --> W2
    end
    W2 -->|"TaskCommand"| Q["Bounded channel - TaskSendError when full"]
    Q -->|"wake hook: Mock condvar, Win32 WM_TASK_WAKE, default none"| DRAIN

    subgraph UITHREAD["UI thread - all widget access lives here"]
        DRAIN["wait_event / poll_event / dispatch_events / run_until_closed"]
        DRAIN --> T1["1. drain_task_commands - FIFO"]
        T1 --> T2["2. task notifications outrank the backend event just observed"]
        T2 --> T3["3. pre_dispatch - layout recompute, focus bookkeeping, picker echoes"]
        T3 --> T4["4. Ui::on_* callbacks, then the application handler"]
    end
```

*Figure 7 — The concurrency model and the publish order inside one drain cycle
(verified against `src/ui.rs` and `src/async_ui.rs`).*

The ordering guarantees, precisely:

- **Task commands before events.** Commands posted while the loop was blocked outrank
  the event that woke it: their lifecycle notifications (`UiEvent::Task`) are returned
  first, and the backend event is re-queued for the next call.
- **Drain at every loop entry.** `wait_event`, `poll_event`, `dispatch_events*`, and
  `run_until_closed*` all drain the command queue first; a mutation command for a
  removed widget counts as *rejected* in the `TaskDrainReport` instead of panicking.
- **The wake marker is internal.** The `TasksPending` transport event is consumed while
  draining and never surfaces to application code.
- **Callbacks before the handler.** Registered `Ui::on_*` callbacks run inside
  `pre_dispatch`, before the application handler, so a callback can adjust state the
  handler then observes. Layout-root recompute and focus bookkeeping happen in the same
  step.
- **No runtime, no executor.** Cancellation is by proxy lifetime; correctness comes from
  the single-threaded drain, not from synchronization in widget code.

## 7. Compile-time topology

The second architecture dimension is which code exists in a given build. One shared
source tree compiles down to whichever backend the target OS **and** the enabled features
allow; no native backend is enabled by default.

```mermaid
flowchart LR
    FEAT1["gtk-backend"] --> GATE1["cfg all - target_os linux + feature"] --> MOD1["linux_gtk.rs in the build"]
    FEAT2["windows-backend"] --> GATE2["cfg all - target_os windows + feature"] --> MOD2["windows_win32.rs in the build"]
    FEAT3["cocoa-backend - in development"] --> GATE3["cfg all - target_os macos + feature"] --> MOD3["macos_cocoa.rs in the build"]
    DEF["default = no backend"] --> MOCKN["mock.rs - always compiled, every target"]
    MOD1 --> RULE["Rule - exactly one native backend per build"]
    MOD2 --> RULE
    MOD3 --> RULE
```

*Figure 8 — Compile-time selection. Feature gates control what is built, target gates in
`Cargo.toml` control what can be built, and the Mock backend plus the shared model are
always present — which is what makes headless CI meaningful.*

| Feature | What it adds | Rules |
|---|---|---|
| `default = []` | Nothing native — Mock + shared model only | The default build is a working, headless library |
| `gtk-backend` | `gtk4`, `gdk4-wayland`, `gdk4-x11` deps, `linux_gtk.rs` | Linux target gate; never combine with another native feature |
| `windows-backend` | `windows`, `windows-core` deps, `windows_win32.rs` | Windows target gate; never combine with another native feature |
| `cocoa-backend` | `cocoa`, `objc` deps, `macos_cocoa.rs` | macOS target gate; in development (compile-verified off-Mac) |
| `vulkan-demo` | `ash` — the `VulkanCanvas` demo surface | Backend-independent opt-in |
| `property-grid`, `styled-text`, `webview` | Advanced-control families (ADV-002); `advanced-controls` aggregates all three | Feature-gated; `host_advanced_control` refuses with a typed error where unimplemented (Mock and Win32 host PropertyGrid today) |
| `bench` | Criterion toolchain for the bench targets | Host-only; keeps the default example/test graph free of it (B-452) |

Consequences worth knowing: `cargo check --examples` must pass on every platform with
no features (CI enforces it), which is why every native example is gated and carries a
fallback `main`; and advanced-control work lands behind its own feature so the desktop
v1 surface stays stable.

## 8. Where the guarantees are proven

| Concern | Architectural mechanism | Evidence |
|---|---|---|
| Portability | One `Backend` seam; `WidgetSpec` crosses as data | Figures 1–3; `docs/backend-development.md` |
| Testability | Mock is always compiled and is the semantic reference | `tests/functional_flow.rs`, `docs/test-plan.md` |
| Contract reliability | Kind guards from one applicability table; typed errors | Figure 4; `WidgetProperty` matrix test (B-380) |
| Input fidelity | Normalized `UiEvent` vocabulary; callbacks before handler | Figure 7; book Chapter 9 (`docs/widget-reference.md`) |
| Concurrency safety | No runtime; bounded `UiProxy`; single-threaded drain | Figure 7; `src/async_ui.rs` |
| Honest capability reporting | Capability queries + refusing defaults + claim ledger | Figure 3; `docs/claim-evidence-ledger.md` |
| Performance | Taffy layout with no webview in the stack | `docs/benchmark-results.md`, `docs/benchmarks/comparison.md` |
| FFI safety | Ownership rules per lane; no panics across FFI | `docs/backend-development.md` § 6 |
| Operability | Matrixed CI lanes L0–L4 and screenshot evidence | `docs/testing-matrix.md` |

## 9. Keeping this page true

- **Who owns it:** changes to `src/ui.rs`, `src/widgets.rs`, `src/events.rs`,
  `src/backend/*`, or the feature/target gates in `Cargo.toml` must update this page in
  the same change — the same maintenance index that keeps book Chapter 4 honest
  (`book/meta/SOURCES.md`) lists this file.
- **Figure 1 is canonical.** It is reproduced from `README.md` § Architecture; fix the
  README first, then mirror it here (and in book Figure 4.1).
- **No unverified diagrams.** Each new figure is checked against `src/` at the revision
  that adds it; when a detail cannot be verified from the source, leave it out.
- **Claims mirror the matrix.** Never state a lane capability here that
  `docs/testing-matrix.md` and the [ledger](../claim-evidence-ledger.md) do not support.

## Further reading

- [`docs/architecture/README.md`](README.md) — the architecture documentation hub and
  the decision-record (ADR) index.
- [`docs/backend-development.md`](../backend-development.md) — per-backend internals:
  Win32 message bridges and properties, GTK refcounting, Cocoa registries, FFI rules.
- [`book/part-1-foundations/ch-04-architecture.md`](../../book/part-1-foundations/ch-04-architecture.md)
  — the chapter version, including a traced click from OS message to handler.
- [`docs/widget-reference.md`](../widget-reference.md) — the public widget and event API.
- [`docs/testing-matrix.md`](../testing-matrix.md) — the live platform/test matrix.
- [`docs/macos.md`](../macos.md) — the Cocoa lane's design, status, and runbook.
- Skills: [`add-widget`](../../.github/skills/add-widget/SKILL.md),
  [`test-matrix`](../../.github/skills/test-matrix/SKILL.md),
  [`cocoa-backend`](../../.github/skills/cocoa-backend/SKILL.md).
