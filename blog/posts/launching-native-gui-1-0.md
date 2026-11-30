---
title: "Launching Native GUI 1.0: Real Native Desktop Controls for Rust"
date: 2026-10-18
author: "Chris Liebert"
tags: [announcement, 1.0, native desktop, architecture]
status: draft
summary: "One shared Rust API compiling to real Win32, GTK4, and AppKit controls — with no webview runtime and a deterministic headless Mock backend for CI."
---

> **Draft.** This post is written for the 1.0.0 release, which has not been published to crates.io yet. Until it is, use Native GUI from [GitHub](https://github.com/chrisliebert/native-gui-rs) as a git dependency.

Native GUI 1.0.0 is ready for release on [crates.io](https://crates.io/crates/native-gui) and [GitHub](https://github.com/chrisliebert/native-gui-rs).

Native GUI gives Rust desktop applications one clean, expressive widget and event API that compiles directly to genuine host operating system controls: **Win32** on Windows, **GTK4** on Linux, and **Cocoa/AppKit** on macOS, alongside **Web** (DOM), **TUI** (terminal cells), and a headless **Mock** backend for deterministic testing.

There is a particular kind of desktop application that feels instantly right. Its menus behave like native menus. Its text inputs select, drag, and handle text the way the operating system taught you to expect. Its dialogs, lists, keyboard shortcuts, resize behavior, and window decorations do not feel like a website dressed up in a desktop costume.

That feeling is what Native GUI is built to deliver.

---

## 1. The Problem

For years, building a graphical desktop application in Rust has forced developers into an uncomfortable architectural compromise between two extremes:

1. **The Webview Wrapper (Tauri, Electron):** Applications embed a browser engine to render HTML, CSS, and JavaScript, bridging UI interactions back to Rust over an asynchronous inter-process communication (IPC) channel. While host-webview systems like Tauri 2 eliminate the burden of bundling Chromium, the browser architecture remains. Every state update must undergo JSON serialization, transit across IPC boundaries, and incur DOM allocations and garbage-collection pressure. More fundamentally, an embedded browser does not behave like a native desktop app: native window menus, OS accessibility trees, system font rasterization, high-DPI scaling policies, and low-latency input handling require endless workarounds.
2. **The Custom GPU Renderer (egui, iced):** Applications bypass browser engines by rasterizing custom geometric primitives directly to the GPU using OpenGL, Vulkan, or WebGPU. While this keeps application logic inside Rust, it introduces the uncanny valley of desktop interfaces. When a library rasterizes its own push buttons, text inputs, menus, and scrollbars from raw triangles, it must independently recreate the entire visual, behavioral, and accessibility contract of each host operating system. In practice, platform integration features that users depend on—such as complex Input Method Editors (IME) for East Asian typography, native spellchecking, bidirectional text shaping, screen reader integration via operating system accessibility trees (UI Automation on Windows, AT-SPI on Linux, NSAccessibility on macOS), and native system dialogs—are either missing, fragile, or require years of parallel reinvention.

These trade-offs are not aesthetic abstractions; they are quantifiable in memory footprint, launch latency, and binary size. Measured in bare-window release benchmarks on a Windows 11 x64 reference host (`BENCHMARKS.md`, 2026-11-30):

| Framework | Release Binary | Time-to-Window (median) | Working Set (own process) |
|---|---|---|---|
| **Native GUI (Win32)** | **1.19 MiB** | **12.5 ms** (P10/P90 9.9 / 14.2 ms) | **11.78 MiB** |
| Tauri 2 (WebView2) | 7.88 MiB (+ WebView2 runtime) | 18.2 ms (page loaded: 204.7 ms) | 24.52 MiB (main process; child WebView2 processes separate) |
| egui 0.32 (glow) | 4.02 MiB | 137.1 ms | 62.91 MiB |
| iced 0.14 (wgpu) | 10.30 MiB | 473.6 ms | 150.93 MiB |
| Slint 1.19 | 11.35 MiB | 148.3 ms | 62.89 MiB |
| GPUI 0.2.2 | 10.16 MiB | 335.2 ms | 49.32 MiB |

At **1.19 MiB** release binary (`1.03 MiB` on ARM64 Windows) and **11.78 MiB** working set with real controls ready at **12.5 ms**, Native GUI delivers native desktop performance without embedding Chromium/WebView2 or bundling a custom triangle rasterizer (for reference, an unpacked Electron 44 payload measured 367.40 MiB on disk and 278.30 MiB process-tree working set on the same host). See [`BENCHMARKS.md`](../../BENCHMARKS.md) and [`docs/benchmarks/comparison.md`](../../docs/benchmarks/comparison.md) for the full bare-window and 5,000-row DataGrid methodology.

---

## 2. The Idea: One Shared Model, Authentic OS Controls

The core premise of Native GUI is direct: compile a single, backend-agnostic Rust widget model to genuine operating system controls, without an intermediary rendering engine, custom triangle rasterizer, or embedded browser.

- **Windows:** Win32 controls instantiated via `windows-rs` (`HWND`, styled by `uxtheme.dll`).
- **Linux:** GTK4 widgets managed via `gtk4-rs` (`GtkWidget`, styled by system CSS).
- **macOS:** AppKit controls via modern `objc2` (`NSWindow`, `NSButton`, `NSTextField`, `NSView`).
- **Web:** Genuine DOM elements via `web-sys` on `wasm32-unknown-unknown`.
- **TUI:** ANSI terminal cell-grid widgets via crossterm/termios.
- **Mock:** A headless in-memory backend for deterministic testing.

A push button on Windows is not a texture drawn with DirectX, nor is it an HTML `<button>` inside an Edge webview; it is an authentic Win32 `BUTTON` window handle. A multi-line text input on Linux is a genuine `GtkTextView`. Because the controls belong to the host operating system, they automatically inherit the exact visual styling, animation curves, platform accent colors, high-DPI scaling policies, right-click context menus, and accessibility integrations that the OS vendor maintains.

Achieving cross-platform uniformity without sacrificing native identity requires an explicit architectural boundary. In Native GUI, this is accomplished through compile-time backend polymorphism: `Ui<B: Backend>`. Application code drives a uniform API, while static dispatch routes calls directly to the platform backend at compile time without runtime vtable overhead or scene graph duplication.

---

## 3. The Surprisingly Powerful Part: The Mock Backend

Desktop UI tests have historically faced an impossible choice: either maintain a slow, brittle testing harness that requires real display servers (`xvfb-run`, interactive window stations, or WindowServer connections), or abandon automated testing for the user interface entirely.

Native GUI provides an architectural solution: the **Mock backend** (`native-gui-mock`).

The Mock backend is not a stub or an afterthought; it is a full, zero-dependency implementation of the entire 160-item `Backend` trait (158 methods across 17 functional subsystems). It maintains an in-memory widget tree, records layout passes, tracks visibility and focus states, and enables deterministic event injection:

```bash
# Run headless core tests in seconds — no display server required
cargo test

# Run example-embedded integration walkthroughs headlessly
cargo test -p native-gui-examples --examples
```

With Mock, a file manager can test navigation, selection, and copy/move behavior headlessly. A text editor can test document dirtiness, undo/redo stacks, and find-and-replace loops. A calculator can test expression evaluation and keyboard input. The WYSIWYG editor can test JSON serialization, commands, history, and canvas pointer interactions. Native smoke tests still matter, but they no longer have to carry the entire weight of regression testing.

---

## 4. The Screenshot Tour

Native GUI is evidenced visually. Here is a tour through controls and compositions captured across native platform runners:

![Real native desktop window decorations and controls](../../docs/screenshots/blog/native-window.png)

*Real desktop windows with native OS decorations, menus, and controls — not a simulated viewport.*

![One shared UI model flowing to native backends](../../docs/screenshots/blog/architecture-diagram.png)

*One shared UI model dispatching through the Backend trait seam to native platform lanes.*

![Native DataGrid with selection and updates](../../docs/screenshots/blog/data-grid.png)

*Virtualized tabular data with selection, activation, and inline cell editing.*

![Desktop composition: split panes and tabs](../../docs/screenshots/blog/desktop-composition.png)

*Structural layout composition: split panes, tabs, group boxes, and nested flex containers.*

![Rich widget vocabulary across dialogs, inputs, and progress](../../docs/screenshots/blog/widget-vocabulary.png)

*Growing widget vocabulary: dialogs, pickers, progress bars, text areas, and inputs.*

Explore the full collection of over 75 runnable applications and widget demonstrations in our [Screenshot Gallery](../../docs/screenshot-gallery.md).

---

## 5. A Small API with Real Leverage

Building a native UI begins with idiomatic, safe Rust:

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

### Unidirectional Event Loop & Signal State
Applications handle user interactions through an event-driven loop. When an actionable event occurs (a button click, a text edit, a date selection), the platform toolkit invokes an internal callback, which the backend normalizes into a typed `UiEvent`. For reactive state management, Native GUI also provides lightweight `Signal<T>` primitives that notify subscribers synchronously on mutation without macro boilerplate.

### Thread-Safe Background Workers (`UiProxy`)
Operating systems strictly mandate that UI widgets must only be mutated from the main application thread. Native GUI enforces this platform safety through `UiProxy`:
- `ui.task_proxy()` returns a thread-safe (`Send + Sync`) proxy handle.
- Background worker threads post commands into a bounded FIFO queue without taking locks on `Ui`.
- On every tick of the event loop, `Ui` drains the queue and applies mutations directly to native controls on the main thread.

---

## 6. What's in 1.0.0

The 1.0.0 release includes:

- **34 Widget Kinds:** `Window`, `Container`, `Label`, `Button`, `RadioButton`, `Slider`, `SpinBox`, `Separator`, `GroupBox`, `Tabs`, `Image`, `DatePicker`, `LinkLabel`, `ListView`, `TreeView`, `SplitPane`, `FileChooserDialog`, `AlertDialog`, `TextInput`, `TextArea`, `VulkanCanvas`, `MetalCanvas`, `Checkbox`, `ComboBox`, `ProgressBar`, `DataList`, `DataGrid`, `Canvas`, `ColorDialog`, `FontDialog`, `Toolbar`, `Calendar`, `RichText`, and `MultiSelect`.
- **Native Desktop Backends:** Backends for Windows (Win32), Linux (GTK4), and macOS (Cocoa with live Apple Silicon capture evidence across 71/73 window-scoped examples), alongside Web (DOM) and TUI (terminal cells).
- **Headless Mock Oracle:** An in-memory test backend that runs without a display server.
- **Strict Safety Boundary:** Zero `unsafe` blocks in core widget/event/layout/state architecture (only two bounded, SAFETY-commented raw-window-handle interop calls in `window_handle.rs`). All platform FFI is quarantined in dedicated backend crates (`native-gui-win32`, `native-gui-gtk`, `native-gui-cocoa`).
- **Explicit Error Contracts:** Unsupported platform operations return explicit `GuiError::UnsupportedCapability` rather than failing silently. Kind-guards prevent invalid property operations across all backends via a centralized 59 × 34 matrix (2,006 cells).
- **Microbenchmarked Performance:** Widget property mutations execute in 26–103 ns. Event dispatch takes 60–93 ns.
- **Accessibility:** All 34 widget kinds map to standardized `AccessibleRole` definitions, with active bindings to Windows UI Automation and GTK AT-SPI.
- **Comprehensive Documentation:** Architecture invariants ([`docs/reference/architecture.md`](../../docs/reference/architecture.md)), the full widget contract reference ([`docs/reference/widget-reference.md`](../../docs/reference/widget-reference.md)), plus tutorials, cookbook recipes, and migration guides.

---

## 7. What's Next: The Advanced Controls Roadmap

Native GUI 1.0 establishes the core foundation. Our public roadmap is focused on expanding developer capabilities:

1. **PropertyGrid Native Inline Editors:** Full suite of in-place editing controls (embedded text inputs, color swatches, dropdowns, modal triggers) built on our two-phase transactional editing engine.
2. **StyledText & Syntax Highlighting:** Code editing with line numbers, gutter annotations, and syntax highlighting hooks.
3. **Optional WebView Integration:** An opt-in webview container for hybrid scenarios (such as rendering HTML documentation or OAuth flows) without forcing the rest of the application into a web runtime.
4. **WYSIWYG Visual Designer (`apps/native-gui-builder`):** A drag-and-drop UI designer with live code generation and `.native-gui-design.json` schema support, built using Native GUI itself.

---

## 8. How to Help

Native GUI is an open-source, MIT-licensed project built in public:

- **Contribute:** Help expand native macOS AppKit parity, write conformance tests, or contribute native canvas fixtures. Read our [Contributing Guide](../../CONTRIBUTING.md).
- **Sponsor:** Fund ongoing parity engineering, accessibility audits, and release infrastructure through [GitHub Sponsors](https://github.com/sponsors/chrisliebert).
- **Adopt:** Build your next desktop tool or internal application with Native GUI and share your feedback.

---

## 9. Getting Started

Until 1.0.0 is on crates.io, add Native GUI as a git dependency:

```bash
cargo add native-gui --git https://github.com/chrisliebert/native-gui-rs
```

Or configure specific backend features:

```toml
[dependencies]
native-gui = { git = "https://github.com/chrisliebert/native-gui-rs", features = ["full"] }
```

After the crates.io release, `cargo add native-gui@1.0` (or `version = "1.0.0"`) works instead.

To explore the codebase and run native demonstrations locally:

```bash
git clone https://github.com/chrisliebert/native-gui-rs.git
cd native-gui-rs

# Run headless tests
cargo test

# Run the comprehensive Controls Laboratory on Windows
cargo run -p native-gui-examples --example gui_controls_lab --features windows-backend

# Run on Linux
cargo run -p native-gui-examples --example gui_controls_lab --features gtk-backend

# Run on macOS
cargo run -p native-gui-examples --example gui_controls_lab --features cocoa-backend
```

Desktop software deserves to look, feel, and perform like it belongs on the desktop. We invite you to build with Native GUI today.
