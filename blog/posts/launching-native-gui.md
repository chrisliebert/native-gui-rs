---
title: "Launching Native GUI: Real Native Desktop Controls for Rust"
date: 2026-12-04
author: "Chris Liebert"
tags: [announcement, architecture, testing]
summary: "One shared Rust API that builds real Win32, GTK4, and AppKit controls, with no webview runtime and a headless Mock backend for CI."
---

Native GUI gives Rust desktop apps one widget and event API that turns into the operating system's own controls: **Win32** on Windows, **GTK4** on Linux, and **Cocoa/AppKit** on macOS. It also ships a **Web** (DOM) backend, a **TUI** (terminal cells) backend, and a headless **Mock** backend for tests.

The source is on [GitHub](https://github.com/chrisliebert/native-gui-rs) under the MIT license. The crate is **not on crates.io yet**, so for now you add it as a git dependency (see [Getting started](#getting-started) below).

Some desktop apps just feel right. Their menus behave like the system's menus. Text boxes select, drag, and handle input the way your OS taught you to expect. Dialogs, lists, shortcuts, and window frames don't look like a website wearing a desktop costume. That feeling is what Native GUI is built for.

---

## The problem

Building a desktop GUI in Rust has usually meant picking one of two compromises:

1. **A webview wrapper (Tauri, Electron).** The app embeds a browser engine and renders HTML and CSS, sending UI events back to Rust over an IPC channel. Tauri 2 uses the system webview instead of bundling Chromium, but the browser model is still there: state updates are serialized, cross a process boundary, and turn into DOM work. Native menus, accessibility trees, font rendering, and high-DPI behavior all have to be bridged.
2. **A custom GPU renderer (egui, iced).** The app draws its own buttons, text boxes, menus, and scrollbars with OpenGL, Vulkan, or WebGPU. Logic stays in Rust, but the library has to rebuild every platform behavior itself: input methods for East Asian text, spellcheck, bidirectional text, screen reader support, and the small details users notice when they are missing.

These trade-offs show up in binary size, memory, and launch time. Here is a bare window, measured as release builds on a Windows 11 x64 machine (full method and raw data in [`BENCHMARKS.md`](../../BENCHMARKS.md) and [`docs/benchmarks/comparison.md`](../../docs/benchmarks/comparison.md)):

| Framework | Release binary | Time to window (median) | Working set (own process) |
|---|---|---|---|
| **Native GUI (Win32)** | **1.19 MiB** | **12.5 ms** (P10/P90 9.9 / 14.2 ms) | **11.78 MiB** |
| Tauri 2 (WebView2) | 7.88 MiB (+ WebView2 runtime) | 18.2 ms (page loaded: 204.7 ms) | 24.52 MiB (main process; WebView2 child processes not included) |
| egui 0.32 (glow) | 4.02 MiB | 137.1 ms | 62.91 MiB |
| iced 0.14 (wgpu) | 10.30 MiB | 473.6 ms | 150.93 MiB |
| Slint 1.19 | 11.35 MiB | 148.3 ms | 62.89 MiB |
| GPUI 0.2.2 | 10.16 MiB | 335.2 ms | 49.32 MiB |

On ARM64 Windows the same Native GUI window is a 1.03 MiB executable. For scale, an unpacked Electron 44 runtime measured 367.40 MiB on disk and a 278.30 MiB process-tree working set on the same machine.

On a MacBook Air (M4), a Native GUI window with AppKit controls appears 137.9 ms after launch, with a 1.35 MiB executable and a 16.11 MiB working set. A minimal Swift `NSWindow` app timed the same way takes 128.4 ms, so most of that time is the macOS launch floor. The macOS table is in [`BENCHMARKS.md`](../../BENCHMARKS.md#macos-macbook-air-m4).

---

## The idea: one shared model, real OS controls

Native GUI compiles one backend-agnostic widget model to the platform's own controls. There is no in-between rendering engine and no embedded browser.

- **Windows:** Win32 controls through `windows-rs` (`HWND`, themed by `uxtheme.dll`).
- **Linux:** GTK4 widgets through `gtk4-rs`.
- **macOS:** AppKit controls through `objc2` (`NSWindow`, `NSButton`, `NSTextField`, `NSView`).
- **Web:** DOM elements through `web-sys` on `wasm32-unknown-unknown`.
- **TUI:** Dependency-free cell-grid widgets in `native-gui-tui`.
- **Mock:** A headless, in-memory backend for tests.

A push button on Windows is a real Win32 `BUTTON` window, not a texture or an HTML `<button>`. A multi-line text box on Linux is a real `GtkTextView`. Because the controls belong to the OS, they pick up its styling, accent colors, DPI scaling, context menus, and accessibility support for free.

The boundary between your app and the platform is a Rust trait. `Ui<B: Backend>` is generic over the backend, so your code calls one API and the compiler routes each call straight to the platform at build time. There is no runtime vtable and no duplicate scene graph. The [backend trait seam post](the-backend-trait-seam.md) goes deeper.

---

## The Mock backend

Desktop UI tests usually need a real display: `xvfb-run`, an interactive Windows session, or a macOS WindowServer connection. That makes them slow and fragile, so many projects skip UI tests altogether.

Native GUI's **Mock backend** (`native-gui-mock`) is a full, zero-dependency implementation of the whole 162-item `Backend` trait (160 methods plus one inherited supertrait method and one associated type). It keeps an in-memory widget tree, records layout passes, tracks visibility and focus, and lets tests inject events:

```bash
# Headless core tests, no display server needed
cargo test

# Example walkthroughs, also headless
cargo test -p native-gui-examples --examples
```

With Mock, a file manager can test navigation, selection, and copy/move. A text editor can test dirty state, undo/redo, and find-and-replace. The visual designer can test its JSON format, commands, history, and canvas clicks. Native smoke tests still matter, but they no longer carry all of the regression testing. The [mock-first testing post](mock-first-testing.md) explains the approach in detail.

---

## The visual designer

Native GUI ships a WYSIWYG designer, `apps/native-gui-builder`, built with Native GUI itself. You can drag widgets onto a canvas, arrange the hierarchy, edit properties in an inspector, undo and redo, and preview the result live. Designs are saved in the `native-gui-design` JSON format. **File > Export Rust source** and **Export runnable project** check the design, show the files and any capability warnings before writing, and refuse to overwrite existing files.

Run it from a checkout:

```bash
cargo run -p native-gui-builder --features <cocoa-backend|gtk-backend|windows-backend> --bin native-gui-builder
```

The [designer export guide](../../docs/guides/designer-export.md) covers backend selection and the generated project layout.

---

## A screenshot tour

![Real native desktop window decorations and controls](../../docs/screenshots/blog/native-window.png)

*Real desktop windows with native OS decorations, menus, and controls.*

![One shared UI model flowing to native backends](../../docs/screenshots/blog/architecture-diagram.png)

*One shared UI model going through the Backend trait to each platform.*

![Native DataGrid with selection and updates](../../docs/screenshots/blog/data-grid.png)

*Virtualized tabular data with selection, activation, and inline cell editing.*

![Desktop composition: split panes and tabs](../../docs/screenshots/blog/desktop-composition.png)

*Split panes, tabs, group boxes, and nested flex containers.*

![Rich widget vocabulary across dialogs, inputs, and progress](../../docs/screenshots/blog/widget-vocabulary.png)

*Dialogs, pickers, progress bars, text areas, and inputs.*

All 76 runnable gallery examples are in the [Screenshot Gallery](../../docs/screenshot-gallery.md).

---

## A small API

Here is a complete counter app:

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

**Events and state.** When something happens (a click, a text edit, a date pick), the platform calls into the backend, which turns it into a typed `UiEvent`. For reactive state there is a small `Signal<T>` type that notifies subscribers when its value changes, with no macros.

**Background work.** Operating systems only let the main thread touch UI widgets. `ui.task_proxy()` returns a `Send + Sync` handle that worker threads use to queue commands. On each tick of the event loop, `Ui` drains the queue and applies the changes on the main thread.

---

## What's in the box

| Item | Count | Where it lives |
|---|---|---|
| Widget kinds | 34 | `WidgetKind` in `crates/native-gui-core/src/widgets.rs` |
| Widget properties | 61 | `WidgetProperty` in the same file |
| Event types | 63 | `UiEvent` in `crates/native-gui-core/src/events.rs` |
| Backend trait | 162 items | `Backend` in `crates/native-gui-core/src/ui.rs` |
| Gallery examples | 76 | `gui_*` targets in `apps/native-gui-examples/examples/` |

- **34 widget kinds:** `Window`, `Container`, `Label`, `Button`, `RadioButton`, `Slider`, `SpinBox`, `Separator`, `GroupBox`, `Tabs`, `Image`, `DatePicker`, `LinkLabel`, `ListView`, `TreeView`, `SplitPane`, `FileChooserDialog`, `AlertDialog`, `TextInput`, `TextArea`, `VulkanCanvas`, `MetalCanvas`, `Checkbox`, `ComboBox`, `ProgressBar`, `DataList`, `DataGrid`, `Canvas`, `ColorDialog`, `FontDialog`, `Toolbar`, `Calendar`, `RichText`, and `MultiSelect`.
- **Native desktop backends** for Win32, GTK4, and Cocoa, with known gaps written down: Cocoa has no Vulkan surface, and Win32 and GTK have no Metal surface. On Apple Silicon, 75 of 76 gallery examples have live Cocoa captures.
- **The color and font pickers** use each platform's own dialog: `ChooseColorW`/`ChooseFontW` on Win32, `gtk::ColorDialog`/`gtk::FontDialog` on GTK4, and `NSColorPanel`/`NSFontPanel` on macOS.
- **A tight safety boundary.** The core widget, event, layout, and state code has no `unsafe` apart from two small, commented raw-window-handle calls in `window_handle.rs`. Platform FFI lives in the backend crates (`native-gui-win32`, `native-gui-gtk`, `native-gui-cocoa`).
- **Clear errors.** Unsupported platform operations return `GuiError::UnsupportedCapability` instead of failing silently. Every property setter checks one shared table of which properties apply to which widget kinds (61 properties × 34 kinds), so setting a slider range on a button returns a typed error on every backend.
- **Accessibility.** All 34 widget kinds map to an `AccessibleRole`, bridged to Windows UI Automation, GTK AT-SPI, and macOS NSAccessibility. Screen reader checks with NVDA, Orca, and VoiceOver are done by hand and written up in the [screen reader audit](../../docs/screen-reader-audit.md); they don't run in CI.
- **Docs:** [architecture invariants](../../docs/reference/architecture.md), the [widget reference](../../docs/reference/widget-reference.md), tutorials, recipes, and migration guides.

### Not in this release

`PropertyGrid` (inline property editors), `StyledText` (a code-editor control), and an embedded `WebView` are **not implemented**. There is no widget kind for any of them. The core crate has a property-grid data model and Cargo feature names reserved for these controls, but no working widgets. If you need one of them today, Native GUI does not provide it.

---

## How to help

- **Contribute:** native macOS parity work, conformance tests, and canvas fixtures are all welcome. Start with the [contributing guide](../../CONTRIBUTING.md), and open an issue or a pull request on GitHub.
- **Sponsor:** support parity work, accessibility checks, and release infrastructure through [GitHub Sponsors](https://github.com/sponsors/chrisliebert).
- **Build something:** try Native GUI for your next desktop tool and tell us how it went.

---

## Getting started

Native GUI is not on crates.io yet. Until it is, add it from GitHub:

```bash
cargo add native-gui --git https://github.com/chrisliebert/native-gui-rs
```

Without a backend feature, apps run headlessly on the Mock backend. To open real windows, turn on the backend for your platform in `Cargo.toml`:

```toml
[dependencies]
# Pick one: windows-backend, gtk-backend, or cocoa-backend
native-gui = { git = "https://github.com/chrisliebert/native-gui-rs", features = ["gtk-backend"] }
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
