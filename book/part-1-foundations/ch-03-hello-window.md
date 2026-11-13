# Chapter 3 — Hello, Window

![Chapter 3 Illustration](../media/ch03-1792459156660-d071a418.jpg)

> **The Veiled Threshold**
> *Parting the heavy velvet drapes, a seeker finds a celestial portal carved with crescent moon phases unlocked by an antique brass key. Beyond the threshold, space itself swirls in a luminous cosmic vortex of violet mist and distant stars. On the checkerboard floor below, an open grimoire filled with geometric diagrams and train ticket #3 marks where the known rules of space begin to bend, beckoning the traveler into the unknown.*
>
> **The Engineering Reality**
> A key turns, a door opens, and on the other side the rules are different. Your first window is that door. On this side is ordinary Rust: a struct, two methods, a `main`. On the other side, the operating system takes over: it gives you a real window (an `HWND` on Windows, a GTK window on Linux, an `NSWindow` on macOS) and starts sending you clicks and key presses. This chapter writes the thirty lines that open the door and then shows what `app::run` does on the far side.

Every framework should be judged by its first thirty lines. This chapter builds a
complete, runnable native window — the same source on Windows, Linux, and headless
CI — and then opens the hood far enough that the rest of the book has an anchor. By
the end you will know the bootstrap, the feature flags that choose your platform, and
what actually happens when the window appears.

**In this chapter:**

- The complete first app — one `main`, no platform code.
- The Cargo setup that selects a backend per build.
- What `app::run` does on your behalf.
- Error handling with `GuiResult`.
- The lower-level `Ui` API, used in tests and when you need the loop yourself.
- Where this fits in a real project (the starter template).

## The whole app

This is the starter-template listing from `starter-template/src/main.rs`, adapted
for the book as the canonical "first app" of the project:

<!-- sample: standalone crate=native-gui -->
```rust
use native_gui::prelude::*;

#[derive(Clone)]
enum Msg {
    Increment,
}

struct Counter {
    count: i32,
    label: WidgetId,
    routes: Routes<Msg>,
}

impl<B: Backend> App<B> for Counter {
    fn build(&mut self, ui: &mut Ui<B>) -> GuiResult<WidgetId> {
        let window = ui.create(WidgetKind::Window, Some("Counter"))?;
        let button = ui.create(WidgetKind::Button, Some("+1"))?;
        self.label = ui.create(WidgetKind::Label, Some("Count: 0"))?;
        ui.attach(window, self.label)?;
        ui.attach(window, button)?;
        self.routes.on(button, Msg::Increment);
        Ok(window)
    }

    fn update(&mut self, ui: &mut Ui<B>, event: UiEvent) -> GuiResult<AppFlow> {
        if let Some(Msg::Increment) = self.routes.translate(&event) {
            self.count += 1;
            ui.set_text(self.label, &self.count.to_string())?;
        }
        Ok(AppFlow::Continue)
    }
}

fn main() -> GuiResult<()> {
    // `WidgetId(0)` is only a placeholder: `build` assigns the label id.
    let mut counter = Counter {
        count: 0,
        label: WidgetId(0),
        routes: Routes::new(),
    };

    if app::has_native_backend() {
        return app::run("Counter", counter);
    }

    // Default features: build the same app headlessly on the Mock backend so
    // this example still proves the graph constructs, then exit.
    let mut ui = Ui::new(MockBackend::default());
    let window = counter.build(&mut ui)?;
    ui.show(window)?;
    println!(
        "first_app: no backend feature enabled; built the counter on the Mock backend ({} widgets).",
        ui.widget_count()
    );
    Ok(())
}
```

A real application does not need the `main`-level guard — it ships with a backend
feature enabled. The guard exists so that this example — which doubles as the
tutorial's — runs meaningfully under `cargo run --example first_app` with default
features in CI.

| Windows · Win32 | macOS · Cocoa | Linux · GTK4 |
|:---:|:---:|:---:|
| [![Minimal native window on Windows Win32](../../docs/screenshots/windows/widgets/gui_widget_window.png)](../../docs/screenshots/windows/widgets/gui_widget_window.png)<br><sub>Win32 Window</sub> | [![Minimal native window on macOS Cocoa](../../docs/screenshots/macos/widgets/gui_widget_window.png)](../../docs/screenshots/macos/widgets/gui_widget_window.png)<br><sub>Cocoa NSWindow</sub> | [![Minimal native window on Linux GTK4](../../docs/screenshots/linux/widgets/gui_widget_window.png)](../../docs/screenshots/linux/widgets/gui_widget_window.png)<br><sub>GTK4 AppWindow</sub> |

*Figure 3.1: A minimal native window frame initialized across the desktop triad: Windows Win32, macOS Cocoa, and Linux GTK4 (gui_widget_window).*

Three moving parts carry the whole design:

1. **`app::run`** selects the backend for the current build, initializes the platform
   (GTK's `gtk4::init`, the Win32 window class, the Cocoa application), builds your
   widget tree, shows the root window, and owns the event loop until the window
   closes or your app exits.
2. **`impl<B: Backend> App<B>`** is your application. It is generic over the backend,
   so one implementation compiles for every platform. `build` returns the root
   window; `update` receives events *with* `&mut Ui` so it can mutate widgets inline;
   `finish` runs once at shutdown.
3. **`Routes<Msg>`** maps widget ids to your own message type. Instead of matching
   every `UiEvent` variant and comparing `WidgetId`s, your code answers
   `Msg::Increment` — or ignores it, because routing is ignore-by-default.

| Windows · Win32 | macOS · Cocoa | Linux · GTK4 |
|:---:|:---:|:---:|
| [![Native push button on Windows Win32](../../docs/screenshots/windows/widgets/gui_widget_button.png)](../../docs/screenshots/windows/widgets/gui_widget_button.png)<br><sub>Win32 Button</sub> | [![Native push button on macOS Cocoa](../../docs/screenshots/macos/widgets/gui_widget_button.png)](../../docs/screenshots/macos/widgets/gui_widget_button.png)<br><sub>Cocoa NSButton</sub> | [![Native push button on Linux GTK4](../../docs/screenshots/linux/widgets/gui_widget_button.png)](../../docs/screenshots/linux/widgets/gui_widget_button.png)<br><sub>GTK4 Button</sub> |

*Figure 3.2: Native push button control across Windows Win32, macOS Cocoa, and Linux GTK4 (gui_widget_button).*

Chapter 7 dissects the app pattern and the routing system in depth. For now, the
important claim: **nothing in this listing is platform-specific.** There is no
`#[cfg]`, no `gtk4::` or `windows::` import, no backend type named anywhere.

## The Cargo setup

The library ships with **no default native backend**. Its `full` default includes
Mock and optional core modules; `default-features = false` removes them unless
you explicitly select them. A lean shared-model consumer needs no backend, but
the starter uses both Mock and `Routes`, so it requests `mock` and `routes`.

For your own application, mirror the starter template's manifest
(`starter-template/Cargo.toml`):

```toml
[dependencies]
native-gui = { git = "https://github.com/chrisliebert/native-gui-rs", default-features = false, features = ["mock", "routes"] }

[features]
default = []
windows-backend = ["native-gui/windows-backend"]
gtk-backend = ["native-gui/gtk-backend"]
cocoa-backend = ["native-gui/cocoa-backend"]
```

The backend features resolve to platform-specific dependencies through target gates
in the library's manifest — `windows-rs` only on Windows, `gtk4-rs` only on Linux,
AppKit only on macOS. Enabling `gtk-backend` on Windows is a compile error
waiting to happen; the features are intended one per build:

```bash
cargo run --features windows-backend --example first_app   # Windows: HWND + real controls
cargo run --features gtk-backend --example first_app       # Linux: GTK4 window
cargo run --features cocoa-backend --example first_app     # macOS: AppKit window
cargo run --example first_app                              # No feature: Mock, builds and exits
```

The starter's cfg-free entry point keeps its explicit Mock fallback available
even in a native build. For a native-only lean consumer, omit `mock` and avoid
referencing `MockBackend`; generated native design applications follow that
separate profile.

> **Platform note.** On a machine with multiple backends available as dependencies
> (a CI cross-check host, for example), always pass exactly one backend feature.
> The library never enables two native toolkits in a single build.

## What `app::run` does

The bootstrap is small enough to describe completely. In `crates/native-gui/src/app.rs`, `run`:

1. **Selects the backend** with compile-time configuration. On Windows with
   `windows-backend`, it constructs a `Win32Backend` against a window class named
   `NativeGuiApp` (the name platform tooling — the screenshot capture scripts —
   recognizes; a *window class* is Windows' name for a template that every window of
   that kind is created from). On Linux with `gtk-backend`, it calls `gtk4::init()` and derives a
   normalized GTK application id from the window title. On macOS with
   `cocoa-backend`, it constructs the AppKit backend. With no backend feature, it
   constructs `MockBackend::default()`.
2. **Calls `App::build`**, receiving your root window. If `build` returns a widget
   that is not a `WidgetKind::Window`, `run` rejects it with a typed error.
3. **Applies the title** to the root window, shows it, and **owns the event loop**:
   each event is dispatched with the layout-root recompute and focus bookkeeping
   applied first, then registered callbacks (`Ui::on_window_close`,
   `on_menu_item_selected`, …), then your `App::update`.
4. **Exits** when the window closes or `update` returns `AppFlow::Exit`, then calls
   **`App::finish`** for teardown — the natural home for final saves.

```mermaid
sequenceDiagram
    participant Main as main()
    participant Run as app::run
    participant Backend as Platform Backend<br/>(Win32 · GTK4 · Cocoa)
    participant App as Counter<br/>(App)
    participant Ui as Ui Context
    participant OS as OS Window<br/>Subsystem

    Main->>Run: app::run("Counter", counter)
    Run->>Backend: Backend::new() [selects platform lane]
    Run->>Ui: Ui::new(backend)
    Run->>App: build(&mut ui)
    App->>Ui: ui.create(WidgetKind::Window, "Counter")
    Ui->>Backend: create_window(...)
    Backend->>OS: CreateWindowExW / gtk_application_window_new / NSWindow init
    App->>Ui: ui.create(Button) & ui.attach(...)
    App-->>Run: return Ok(window_id)
    Run->>Ui: ui.show(window_id)
    Ui->>OS: ShowWindow / gtk_widget_show / makeKeyAndOrderFront:

    loop Native Message Pump
        OS->>Backend: Raw window message / signal
        Backend->>Ui: dispatch_events() -> UiEvent
        Ui->>App: update(&mut ui, event)
        App->>Ui: ui.set_text(label, count)
        Ui->>Backend: set_text(...)
        Backend->>OS: SetWindowTextW / gtk_label_set_text / setStringValue:
    end

    OS->>Run: Window closed or AppFlow::Exit
    Run->>App: finish(&mut ui)
    Run-->>Main: return Ok(())
```
*Figure 3.3: The Native Control Bootstrap and Runloop Lifecycle: from `app::run` initialization through native control instantiation, layout-directed showing, message pump dispatch, and graceful teardown.*

Two helpers expose the compile-time choice to your own code, without duplicating the
`cfg!` logic:

```rust
if !app::has_native_backend() {
    eprintln!("no backend feature enabled; build with --features gtk-backend, \
               windows-backend, or cocoa-backend to see a window");
    return Ok(());
}
println!("running on the {} backend", app::backend_name());
// one of "win32", "gtk", "cocoa", "web", "tui", "mock", or "none"
```

Examples use exactly this pattern so that a default-features `cargo run` prints an
actionable hint instead of blocking on a window that cannot appear.

## Errors: `GuiResult` all the way down

Nothing in the API panics on ordinary failures. Widget operations return
`GuiResult<T>` — `Result<T, GuiError>` — and `GuiError` names what went wrong. The
five variants you will meet first (the full enum in `crates/native-gui-core/src/error.rs`
has a few more, and Chapter 39 walks through all of them):

<!-- sample: standalone crate=native-gui -->
```rust
#[non_exhaustive]
pub enum GuiError {
    WidgetNotFound(u64),
    InvalidParentChild { parent: u64, child: u64 },
    UnsupportedWidget(&'static str),
    UnsupportedCapability(String),
    Backend(String),
    // ... plus ResourceExhausted and three layout errors
}
```

- `WidgetNotFound` — an id that was never created (or was removed).
- `InvalidParentChild` — an attach that would break the tree (wrong root, cycle).
- `UnsupportedWidget(name)` — the operation exists but not for this widget kind;
  the name identifies the operation.
- `UnsupportedCapability(name)` — the operation is valid, but this backend does not
  implement it; degradation is expected and explicit. The rule for every lane is to
  return this rather than silently ignore a request it cannot honor — this variant is
  the whole refusal mechanism in one line.
- `Backend(message)` — a platform call failed; the backend supplies context.

The remaining variants are rarer: `ResourceExhausted` (the OS ran out of something,
such as window handles) and three layout errors for impossible sizes or settings. The
`#[non_exhaustive]` marker means the list may grow, so a `match` on `GuiError` needs a
final `_ =>` arm.

Because `GuiError` implements `std::error::Error` and `main` may return
`GuiResult<()>`, the first app ends with `app::run("Counter", counter)` and no
`unwrap` ceremony. When you need to distinguish failure modes (usually in tests, or
to fall back on `UnsupportedCapability`), match on the variants directly — Part II
shows the patterns.

## The layer underneath: `Ui` directly

`app::run` is a convenience, not the API. Everything it does sits on top of the same
public primitives you can drive yourself:

<!-- sample: standalone crate=native-gui -->
```rust
use native_gui::backend::mock::MockBackend;
use native_gui::{ContainerDirection, Ui, WidgetKind};

fn main() -> native_gui::GuiResult<()> {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let window = ui.create(WidgetKind::Window, Some("Demo"))?;
    let container = ui.create(WidgetKind::Container, None)?;
    let label = ui.create(WidgetKind::Label, Some("Hello"))?;

    ui.set_container_direction(container, ContainerDirection::Vertical)?;
    ui.attach(window, container)?;
    ui.attach(container, label)?;
    ui.show(window)?;
    Ok(())
}
```

This is the shape used throughout the repository's tests: build a graph on
`MockBackend`, exercise it, assert on `ui.widget(id)` and `ui.widget_count()`. It is
also the shape to use when you need a custom event loop — `Ui::wait_event`,
`Ui::poll_event`, `Ui::dispatch_events`, and `Ui::run_until_closed` are all public,
and Chapter 9 covers each one with its ownership rules.

The relationship in one line: **`App` + `app::run` = `Ui` + your event loop,
batteries included.**

## Starting a real project

The `starter-template/` directory is this chapter compressed into a repository you
can copy: a `Cargo.toml` with the three backend features (and an empty default), a
`main.rs` with the counter app, and a README explaining the two commands that matter:

```bash
cargo run --features gtk-backend        # or windows-backend / cocoa-backend
cargo run                               # Mock: verifies the tree builds, exits
```

Adopt its layout — one crate, the app type in `main.rs` (or a small module tree),
the shared model doing the heavy lifting — until you have a reason to separate
concerns. When you do grow, the repository's own pattern scales with you: shared
application core in one module, thin per-platform entry points, and a headless
`mock_*` walkthrough exercising the core without a display (Part V shows four
applications built exactly this way).

## Summary

- A complete native app is one `main` and one `App<B>` implementation: `build`
  returns the root window, `update` handles events with `&mut Ui`, `finish` tears
  down.
- `app::run` picks the backend from Cargo features, normalizes platform startup,
  applies the title, owns the loop, and calls `finish`.
- With no backend feature, the same source runs headlessly on `MockBackend` —
  which is why headless CI can exercise real example code.
- `GuiResult`/`GuiError` carries every ordinary failure; `UnsupportedCapability` is
  the explicit-degradation channel that the rest of the book relies on.
- `Ui::new` + `create`/`attach`/`show` is the layer below the bootstrap and the
  layer tests use.
- The starter template is the fastest correct way to begin a new application.

## Try it

1. Build and run the first app three ways:

```bash
cargo run --example first_app                              # Mock lane
cargo run --features gtk-backend --example first_app       # Linux native
cargo run --features windows-backend --example first_app   # Windows native
```

2. Add a second button that decrements the counter. (Hint: add a `Msg` variant, a
   route, and one more arm in `update`.)
3. Break it on purpose: return the button id from `build` instead of the window id,
   run, and read the error `app::run` produces. Then check `crates/native-gui/src/app.rs` to find where
   that check lives.

*Sources:* `starter-template/src/main.rs`, `crates/native-gui/src/app.rs`, `crates/native-gui/src/prelude.rs`,
`crates/native-gui-core/src/error.rs`.

**Next:** [Chapter 4 — The Architecture: One Model, Four Desktop Lanes](ch-04-architecture.md) →
