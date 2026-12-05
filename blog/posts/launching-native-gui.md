---
title: "Launching Native GUI: Real Native Desktop Controls for Rust"
date: 2026-12-04
author: "Chris Liebert"
tags: [announcement, architecture, testing]
summary: "One shared Rust API that builds real Win32, GTK4, and AppKit controls, with no webview runtime and a headless Mock backend for CI. Available now on crates.io."
---

Native GUI gives Rust desktop apps one widget and event API, and turns it into the operating system's own controls: **Win32** on Windows, **GTK4** on Linux, and **Cocoa/AppKit** on macOS. It also ships a **Web** (DOM) backend, a **TUI** (terminal cells) backend, and a headless **Mock** backend for tests.

The crate is available on [crates.io](https://crates.io/crates/native-gui), and the source is on [GitHub](https://github.com/chrisliebert/native-gui-rs) under the MIT license. [Getting started](#getting-started) below shows how to add it.

Some desktop apps just feel right. Their menus act like the system's menus. Text boxes select, drag, and take input the way your OS taught you to expect. Dialogs, lists, shortcuts, and window frames don't look like a website wearing a desktop costume. Native GUI is built for that feeling.

---

## Why Native GUI exists

Rust has earned its place as a systems language. People write operating systems, compilers, databases, and fast network services in it. They pick it because it's memory-safe without a garbage collector, and because you stay in charge of what your program costs at runtime.

But Rust can't make a native desktop app on its own. The language and its standard library stop at the operating system's door. Nothing built in opens a window, places a button, or shows a menu that belongs to Windows, macOS, or Linux. You need a library for that, and until now the choice came down to two compromises: wrap a web browser, or draw every control yourself on the GPU.

Both approaches work, and good apps have shipped on both. Each one still gives up something you chose Rust for. A browser wrapper puts a web runtime and a process boundary between your interface and your logic. A custom renderer has to rebuild, by hand, decades of platform behavior the OS already gives you for free. Neither gets you the small, predictable footprint you expect from compiled systems software, or controls that behave exactly like the rest of the desktop.

Native GUI takes a third path. Rust talks to the operating system's own controls, directly. That's why the project exists.

---

## The problem

Until now, a desktop GUI in Rust has meant picking one of two compromises:

1. **A webview wrapper (Tauri, Electron).** The app embeds a browser engine, renders HTML and CSS, and sends UI events back to Rust over an IPC channel. Tauri 2 uses the system webview instead of bundling Chromium, but the browser model is still there. State updates get serialized, cross a process boundary, and turn into DOM work. Native menus, accessibility trees, font rendering, and high-DPI behavior all have to be bridged.
2. **A custom GPU renderer (egui, iced).** The app draws its own buttons, text boxes, menus, and scrollbars with OpenGL, Vulkan, or WebGPU. Your logic stays in Rust, but the library has to rebuild every platform behavior itself: input methods for East Asian text, spellcheck, bidirectional text, screen reader support, and all the small details people notice the moment they're missing.

You can measure these trade-offs in binary size, memory, and launch time. Here's a bare window, built in release mode on a Windows 11 x64 machine (full method and raw data in [`BENCHMARKS.md`](../../BENCHMARKS.md) and [`docs/benchmarks/comparison.md`](../../docs/benchmarks/comparison.md)):

| Framework | Release binary | Time to window (median) | Working set (own process) |
|---|---|---|---|
| **Native GUI (Win32)** | **1.19 MiB** | **12.5 ms** (P10/P90 9.9 / 14.2 ms) | **11.78 MiB** |
| Tauri 2 (WebView2) | 7.88 MiB (+ WebView2 runtime) | 18.2 ms (page loaded: 204.7 ms) | 24.52 MiB (main process; WebView2 child processes not included) |
| egui 0.32 (glow) | 4.02 MiB | 137.1 ms | 62.91 MiB |
| iced 0.14 (wgpu) | 10.30 MiB | 473.6 ms | 150.93 MiB |
| Slint 1.19 | 11.35 MiB | 148.3 ms | 62.89 MiB |
| GPUI 0.2.2 | 10.16 MiB | 335.2 ms | 49.32 MiB |

On ARM64 Windows, the same Native GUI window is a 1.03 MiB executable. For scale, an unpacked Electron 44 runtime measured 367.40 MiB on disk and a 278.30 MiB process-tree working set on the same machine.

On a MacBook Air (M4), a Native GUI window with AppKit controls appears 137.9 ms after launch, from a 1.35 MiB executable with a 16.11 MiB working set. A minimal Swift `NSWindow` app, timed the same way, takes 128.4 ms. Most of that time is simply macOS starting an app. The macOS table is in [`BENCHMARKS.md`](../../BENCHMARKS.md#macos-macbook-air-m4).

---

## The idea: one shared model, real OS controls

Native GUI compiles one backend-agnostic widget model down to each platform's own controls. Nothing sits in between: no rendering engine, no embedded browser.

- **Windows:** Win32 controls through `windows-rs` (`HWND`, themed by `uxtheme.dll`).
- **Linux:** GTK4 widgets through `gtk4-rs`.
- **macOS:** AppKit controls through `objc2` (`NSWindow`, `NSButton`, `NSTextField`, `NSView`).
- **Web:** DOM elements through `web-sys` on `wasm32-unknown-unknown`.
- **TUI:** Dependency-free cell-grid widgets in `native-gui-tui`.
- **Mock:** A headless, in-memory backend for tests.

A push button on Windows is a real Win32 `BUTTON` window. It isn't a texture, and it isn't an HTML `<button>`. A multi-line text box on Linux is a real `GtkTextView`. Since the controls belong to the OS, they get its styling, accent colors, DPI scaling, context menus, and accessibility support for free.

A Rust trait marks the line between your app and the platform. `Ui<B: Backend>` is generic over the backend: your code calls one API, and the compiler sends each call straight to the platform at build time. No runtime vtable, no duplicate scene graph. Unsafe platform FFI stays in the backend crates, on the other side of that trait.

---

## The Mock backend

Desktop UI tests usually need a real display: `xvfb-run`, an interactive Windows session, or a macOS WindowServer connection. That makes them slow and fragile, and plenty of projects give up on UI tests altogether.

Native GUI's **Mock backend** (`native-gui-mock`) is a complete, zero-dependency implementation of the 162-item `Backend` trait (160 methods, one inherited supertrait method, and one associated type). It keeps an in-memory widget tree, records layout passes, tracks visibility and focus, and lets tests inject events:

```bash
# Headless core tests, no display server needed
cargo test

# Example walkthroughs, also headless
cargo test -p native-gui-examples --examples
```

So a file manager can test navigation, selection, and copy/move. A text editor can test dirty state, undo/redo, and find-and-replace. The visual designer can test its JSON format, commands, history, and canvas clicks. Those tests sit in three layers: unit tests against Mock's in-memory widget tree, functional-flow tests that inject events and check state, and example walkthroughs (`cargo test -p native-gui-examples --examples`). Mock does not prove pixels, native accessibility, or compositor behavior; those still need platform smoke tests and the [screen reader audit](../../docs/screen-reader-audit.md).

---

## The visual designer

Native GUI comes with a WYSIWYG designer, `apps/native-gui-builder`, and it's built with Native GUI itself. Drag widgets onto a canvas, arrange the hierarchy, edit properties in an inspector, undo and redo, and watch a live preview. Designs save as `native-gui-design` JSON. **File > Export Rust source** and **Export runnable project** check the design first, show you the files and any capability warnings before writing anything, and won't overwrite existing files.

Run it from a checkout:

```bash
cargo run -p native-gui-builder --features <cocoa-backend|gtk-backend|windows-backend> --bin native-gui-builder
```

The [designer export guide](../../docs/guides/designer-export.md) covers backend selection and the layout of the generated project.

---

## A screenshot tour

![Real native desktop window decorations and controls](../../docs/screenshots/blog/native-window.png)

*Real desktop windows with native OS decorations, menus, and controls.*

![One shared UI model flowing to native backends](../../docs/screenshots/blog/architecture-diagram.png)

*One shared UI model, passing through the Backend trait to each platform.*

![Native DataGrid with selection and updates](../../docs/screenshots/blog/data-grid.png)

*Virtualized tabular data with selection, activation, and inline cell editing.*

![Desktop composition: split panes and tabs](../../docs/screenshots/blog/desktop-composition.png)

*Split panes, tabs, group boxes, and nested flex containers.*

![Rich widget vocabulary across dialogs, inputs, and progress](../../docs/screenshots/blog/widget-vocabulary.png)

*Dialogs, pickers, progress bars, text areas, and inputs.*

You'll find all 81 runnable gallery examples in the [Screenshot Gallery](../../docs/screenshot-gallery.md).

---

## A small API

Here's a complete counter app:

```rust
use native_gui::prelude::*;

struct CounterApp {
    count: i32,
    label: WidgetId,
    routes: Routes<Msg>,
}

#[derive(Clone)]
enum Msg {
    Increment,
}

impl<B: Backend> App<B> for CounterApp {
    fn build(&mut self, ui: &mut Ui<B>) -> GuiResult<WidgetId> {
        let window = ui.create(WidgetKind::Window, Some("Native Counter"))?;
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
            ui.set_text(self.label, &format!("Count: {}", self.count))?;
        }
        Ok(AppFlow::Continue)
    }
}

fn main() -> GuiResult<()> {
    let app = CounterApp {
        count: 0,
        label: WidgetId(0),
        routes: Routes::new(),
    };

    app::run("Native Counter", app)
}
```

**Events and state.** When something happens, like a click, a text edit, or a date pick, the platform calls into the backend, and the backend hands you a typed `UiEvent`. For reactive state there's a small `Signal<T>` type that tells its subscribers when the value changes. No macros involved.

**Background work.** Operating systems only let the main thread touch UI widgets. `ui.task_proxy()` gives you a `Send + Sync` handle that worker threads use to queue commands. Each tick of the event loop, `Ui` drains the queue and applies the changes on the main thread.

---

## What's in the box

| Item | Count | Where it lives |
|---|---|---|
| Widgets | 37 | 34 core kinds in `WidgetKind` (`crates/native-gui-core/src/widgets.rs`), plus `PropertyGrid`, `StyledText`, and `WebView` |
| Widget properties | 61 | `WidgetProperty` in `crates/native-gui-core/src/widgets.rs` |
| Event types | 77 | `UiEvent` in `crates/native-gui-core/src/events.rs` |
| Backend trait | 162 items | `Backend` in `crates/native-gui-core/src/ui.rs` |
| Gallery examples | 81 | `gui_*` targets in `apps/native-gui-examples/examples/` |

- **34 core widget kinds:** `Window`, `Container`, `Label`, `Button`, `RadioButton`, `Slider`, `SpinBox`, `Separator`, `GroupBox`, `Tabs`, `Image`, `DatePicker`, `LinkLabel`, `ListView`, `TreeView`, `SplitPane`, `FileChooserDialog`, `AlertDialog`, `TextInput`, `TextArea`, `VulkanCanvas`, `MetalCanvas`, `Checkbox`, `ComboBox`, `ProgressBar`, `DataList`, `DataGrid`, `Canvas`, `ColorDialog`, `FontDialog`, `Toolbar`, `Calendar`, `RichText`, and `MultiSelect`.
- **Three higher-level widgets, built on the core kinds:** `PropertyGrid` lays out native editors for a list of named properties (the `property-grid` feature). `StyledText` adds syntax highlighting, undo/redo, find and replace, and markers on top of the native `RichText` control (the `styled-text` feature). `WebView` shows web content with the platform's own browser engine: WebView2 on Windows, `WKWebView` on macOS, and WebKitGTK on Linux. It's opt-in through the `webview` feature, and only there when you ask for it.
- **The color and font pickers** use each platform's own dialog: `ChooseColorW`/`ChooseFontW` on Win32, `gtk::ColorDialog`/`gtk::FontDialog` on GTK4, and `NSColorPanel`/`NSFontPanel` on macOS.
- **A tight safety boundary.** The core widget, event, layout, and state code has no `unsafe` except for two small, commented raw-window-handle calls in `window_handle.rs`. Platform FFI lives in the backend crates (`native-gui-win32`, `native-gui-gtk`, `native-gui-cocoa`).
- **Clear errors.** If a platform can't do something, you get `GuiError::UnsupportedCapability` instead of a silent failure. Every property setter checks one shared table of which properties apply to which core kinds (61 properties × 34 kinds), so setting a slider range on a button returns a typed error on every backend.
- **Accessibility.** All 34 core kinds map to an `AccessibleRole`, bridged to Windows UI Automation, GTK AT-SPI, and macOS NSAccessibility. `PropertyGrid` and `StyledText` are built from those same kinds, so they inherit it. Screen reader checks with NVDA, Orca, and VoiceOver are done by hand and written up in the [screen reader audit](../../docs/screen-reader-audit.md). They don't run in CI.
- **Docs:** [architecture invariants](../../docs/reference/architecture.md), the [widget reference](../../docs/reference/widget-reference.md), tutorials, recipes, and migration guides.

---

## How to help

- **Contribute:** native macOS parity work, conformance tests, and canvas fixtures are all welcome. Start with the [contributing guide](../../CONTRIBUTING.md), then open an issue or a pull request on GitHub.
- **Sponsor:** help pay for parity work, accessibility checks, and release infrastructure through [GitHub Sponsors](https://github.com/sponsors/chrisliebert).
- **Build something:** use Native GUI for your next desktop tool, and tell us how it went.

---

## Getting started

Add Native GUI to your project:

```bash
cargo add native-gui
```

Each platform backend is an optional feature flag. With none turned on, apps run headlessly on the Mock backend, which is handy for tests. To open real windows, turn on the backend for your platform in `Cargo.toml`:

```toml
[dependencies]
# Pick one: windows-backend, gtk-backend, or cocoa-backend
native-gui = { version = "1", features = ["gtk-backend"] }
```

To try the examples locally:

```bash
git clone https://github.com/chrisliebert/native-gui-rs.git
cd native-gui-rs

# Headless tests
cargo test

# The Controls Laboratory on Windows
cargo run -p native-gui-examples --example gui_controls_lab --features windows-backend

# On Linux
cargo run -p native-gui-examples --example gui_controls_lab --features gtk-backend

# On macOS
cargo run -p native-gui-examples --example gui_controls_lab --features cocoa-backend
```

Desktop software should look, feel, and perform like it belongs on the desktop. Give Native GUI a try.
