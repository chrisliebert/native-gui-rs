---
title: "Introducing Native GUI"
date: 2026-09-17
author: "Chris Liebert"
tags: [announcement, architecture]
summary: "A Rust library that compiles a shared widget model to genuine Win32, GTK4, and Cocoa controls — and proves it works with a headless test oracle."
---

> **Note (2026-11-30):** the benchmark figures in this post come from the September 2026 harness and are kept as they were published. Current numbers are in [BENCHMARKS.md](../../BENCHMARKS.md): a bare window shows its real controls 12.5 ms after launch on Windows x64 (14.1 ms on ARM64) with an 11.78 MiB working set and a 1.19 MiB exe. On macOS the same measurement is 137.9 ms, against a Floor.app floor of 128.4 ms (126.9 ms for the plain floor without the profile probe). On Linux, native-gui is 102.4 ms and Tauri's blank window is 68.1 ms; with `NATIVE_GUI_GTK_RENDERER=software` (a runtime choice, not a build flag; the GPU renderer stays the default) native-gui is 21.2 ms.

## The Problem

In 2026, building a desktop graphical user interface in Rust presents an uncomfortable architectural dilemma. Rust itself has matured into an established systems programming language for operating systems, compilers, distributed databases, and high-throughput networking services, offering memory safety without garbage collection and explicit control over runtime overhead. Yet when developers attempt to attach a desktop interface to Rust business logic, the ecosystem channels them toward two architectural extremes, both of which require compromises that undermine the reasons for choosing Rust in the first place.

The first established path is the webview wrapper, represented primarily by Tauri and historically by Electron. These systems embed a web rendering engine to display an interface specified in HTML, CSS, and JavaScript, bridging user interactions back to a Rust process via inter-process communication (IPC). While modern architectures such as Tauri 2 reduce bundle overhead by binding to operating system webviews (WebView2 on Windows or WebKitGTK on Linux) rather than bundling a private Chromium distribution, the fundamental architectural overhead remains. The host operating system must still instantiate a multi-process browser architecture, initialize JavaScript execution contexts, allocate DOM nodes, and manage asynchronous serialization channels. For applications that require high-frequency state updates—such as streaming telemetry dashboards, audio workstations, or dense data tables—every state transition must undergo JSON serialization, transit across IPC boundaries, and incur garbage-collection pressure in the frontend runtime. The user interface and the business logic live in disconnected execution environments.

The alternative path is the custom renderer, represented by immediate-mode toolkits such as egui and retained frameworks such as iced. These libraries bypass browser engines entirely by drawing custom geometric primitives directly to the GPU through OpenGL, Vulkan, or WebGPU backends. This avoids IPC boundaries and keeps application logic inside Rust. However, it introduces what can be characterized as the uncanny valley of desktop interfaces. When a graphical library rasterizes its own push buttons, text inputs, menus, and scrollbars from raw triangles, it must independently recreate the entire visual, behavioral, and accessibility contract of each host operating system. In practice, that contract is rarely fulfilled. System font rasterization hints, subpixel antialiasing curves, text selection behaviors, cursor blinking intervals, high-contrast themes, and platform keyboard navigation fail to match native applications. More critically, platform integration features that desktop users depend upon—such as complex Input Method Editors (IME) for East Asian languages, native spellchecking, bidirectional text shaping, and assistive screen reader integration via operating system accessibility trees (such as UI Automation on Windows, AT-SPI on Linux, and NSAccessibility on macOS)—are either missing, fragile, or require years of parallel reinvention. An application drawn by a custom GPU renderer does not feel like an integrated part of the host operating system; it feels like an embedded game engine.

These trade-offs are not aesthetic abstractions; they are quantifiable in memory footprint and binary geometry. To establish objective baselines rather than relying on vendor estimates, we built an automated, reproducible comparison harness (`scripts/benchmarks/run_comparison.ps1`) that measures minimal single-window release binaries across frameworks under identical conditions on a Windows 11 ARM64 reference host (Qualcomm 12-core architecture):

| Framework | Release Binary | Working Set | Private Commit |
|---|---|---|---|
| **native-gui (Win32)** | **0.67 MiB** (~0.85 MB `release-small`) | **16.84 MiB** | **2.44 MiB** |
| Tauri 2 (WebView2) | 6.68 MiB | 29.64 MiB | Not isolated (multi-process) |
| egui 0.32 (glow) | 3.67 MiB | 65.58 MiB | ~22 MiB |
| iced 0.13 (wgpu) | 8.88 MiB | 129.71 MiB | ~48 MiB |

The measurements demonstrate the structural difference. A minimal native-gui application produces an executable roughly ten times smaller than Tauri 2 and thirteen times smaller than iced. Its private commit—the non-shareable memory allocated directly by the process—is 2.44 MiB. While Tauri achieves competitive startup times, its working set reflects the floor of the browser runtime, which expands as DOM complexity increases. Meanwhile, custom GPU engines carry significant memory floors simply to initialize graphics contexts, surface allocators, and shader pipelines. Neither extreme delivers the lightweight, predictable footprint expected of compiled systems software.

## The Approach

The core premise of `native-gui` is direct: compile a single shared Rust widget model to genuine operating system controls, without an intermediary rendering engine, custom triangle rasterizer, or embedded browser. A push button on Windows is not a simulated texture drawn with DirectX, nor is it an HTML `<button>` inside an Edge webview; it is an authentic Win32 `BUTTON` window handle (`HWND`) instantiated via `user32.dll` and styled by `uxtheme.dll`. A multi-line text input on Linux is not a custom quad layout; it is a genuine `GtkTextView` managed by GTK4. On macOS, controls are genuine AppKit objects (`NSWindow`, `NSButton`, `NSTextField`, `NSView`) driven through modern `objc2`. Because the controls belong to the operating system, they inherit the exact visual styling, animation curves, platform accent colors, high-DPI scaling policies, right-click context menus, and accessibility integrations that the vendor maintains.

Achieving cross-platform uniformity without sacrificing native identity requires a clean architectural boundary. In `native-gui`, this is accomplished through compile-time backend polymorphism. The central interface exposed to application code is `Ui<B: Backend>`, parameterized over a trait `B` representing the target platform. When an application compiles for Windows, Cargo feature flags select the Win32 backend (`crates/native-gui-win32`); on Linux, they select GTK4 (`crates/native-gui-gtk`); on macOS, they select Cocoa (`crates/native-gui-cocoa`); on the web, they select WebAssembly DOM (`crates/native-gui-web`); in terminal environments, they select TUI cell-grids (`crates/native-gui-tui`); and in test harnesses, they select a headless mock implementation (`crates/native-gui-mock`). This abstraction uses static dispatch throughout. There is no dynamic vtable dispatch between the UI manager and the operating system calls, no secondary thread hopping for basic mutations, and no hidden scene graph maintained in parallel with the operating system window hierarchy.

The core library strictly separates high-level widget coordination from platform foreign function interfaces (FFI). Across the core codebase (`crates/native-gui-core/src/{ui,widgets,events,focus,access,properties,declarative,state}.rs`), there are zero `unsafe` blocks. Platform-specific unsafe interactions—such as calling Win32 API functions or manipulating GTK C pointers—are quarantined entirely within their respective backend implementations. Incoming platform notifications (such as Windows window procedures, GTK signal handlers, or Cocoa target-actions) are normalized into a unified enumeration of 63 typed `UiEvent` variants, delivering a predictable event-driven loop to application logic.

Application lifecycle management is handled via the `App<B: Backend>` trait and the `app::run` runner. The interface separates initial construction from state transition logic, while typed routes map widget triggers directly to application messages:

```rust
use native_gui::prelude::*;

#[derive(Clone)]
enum Msg {
    Increment,
}

struct CounterApp {
    count: i32,
    label: WidgetId,
    routes: Routes<Msg>,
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

In this architecture, `App::build` defines the layout hierarchy once, returning the root window identifier to the runner. `app::run` automatically selects the active platform backend at compile time, manages native event loop registration, dispatches system signals, and invokes `App::update` whenever relevant user interactions occur. When compiled without a platform backend flag, `app::run` safely defaults to the headless test backend, allowing the same entry point to verify widget assembly in automated test pipelines without opening a window.

## No Silent Gaps

What distinguishes `native-gui` from previous cross-platform native initiatives is not the scope of its ambition, but the rigor of its boundaries. Historically, libraries attempting to wrap native controls have suffered from vague semantic compromises: features that work on Windows quietly fail on Linux, or methods silently execute as empty no-ops when an operating system lacks a direct API counterpart. In `native-gui`, silent omission is treated as a compiler-grade defect. When an application requests an operation that the underlying backend does not implement or cannot faithfully represent, the library returns an explicit, typed error: `GuiError::UnsupportedCapability(String)`. Application code can inspect the capability name programmatically and degrade cleanly, ensuring that platform divergences are handled intentionally rather than discovered as silent UI bugs in production. A claim without a boundary is marketing.

To verify this contract without depending on fragile end-to-end desktop automation, the project uses `MockBackend` as a semantic oracle. `MockBackend` is an in-memory implementation of the full `Backend` trait, written in safe Rust with no platform dependencies. It tracks the complete tree of widgets, layout constraints, property values, focus states, and queued events. Because the core library is backend-polymorphic, complex component logic can be tested thoroughly in headless environments without a display server or virtual framebuffer. Furthermore, every capability in the project documentation is tied to a strict hierarchy of five evidence tiers:

- **L0 (compile-check):** The code compiles cleanly against target triples and backend features in CI.
- **L1 (headless unit):** Unit tests exercise logic on the headless `MockBackend` reference lane.
- **L2 (headless functional):** Multi-step workflows, layout passes, and event loops execute headlessly on `MockBackend`.
- **L3 (native smoke):** Real platform controls instantiate and respond to signals on live Windows, Linux, and macOS host runners.
- **L4 (captured screenshots):** Visual output is captured from running displays and verified against an automated manifest and visual regression baselines.

If a feature has only reached L1 verification, it is documented as such. We do not claim native parity until L3 and L4 evidence is recorded.

## What Ships Today

Native GUI delivers a comprehensive foundation for native desktop application development in Rust:

- **34 widget kinds:** Fully specified in `ALL_KINDS`, spanning basic controls (`Window`, `Container`, `Label`, `Button`, `TextInput`, `TextArea`, `Checkbox`, `ComboBox`, `ProgressBar`, `RadioButton`, `Slider`, `SpinBox`), structural & grouping primitives (`GroupBox`, `Tabs`, `SplitPane`, `Separator`), rich data views (`DataList`, `DataGrid`, `ListView`, `TreeView`), native pickers & dialogs (`DatePicker`, `Calendar`, `FileChooserDialog`, `AlertDialog`, `ColorDialog`, `FontDialog`), command surfaces (`Toolbar`, `LinkLabel`, `Image`, `RichText`, `MultiSelect`), and hardware/custom graphics surfaces (`Canvas`, `VulkanCanvas`, `MetalCanvas`).
- **162-item Backend trait:** Defining the complete contract for widget lifecycle, container nesting, layout flow, property updates, menu hierarchies, clipboard operations, focus transitions, theming, system tray, drag-and-drop, GPU surface handles, and platform event dispatch across 17 functional subsystems (160 methods, plus one inherited supertrait method and one associated type).
- **Native backends on three desktop platforms:** Backends for Windows 10/11 (`windows-rs`), Linux (`gtk4-rs`), and macOS (Cocoa / AppKit via modern `objc2` with Apple Silicon live runtime verification and MetalCanvas), alongside Web (HTML5 DOM) and TUI (terminal cell-grid) backends.
- **MockBackend headless test oracle:** An in-memory reference backend for UI unit and integration testing without display servers or GPU drivers.
- **Comprehensive test suite:** Deterministic headless unit tests, property-matrix contract tests, and example-embedded integration walkthroughs executed across CI lanes on every commit.
- **150+ runnable examples (75+ native `gui_*` apps and widgets, plus their headless `mock_*` twins):** In `apps/native-gui-examples/examples/`, covering single-widget primitives, multi-pane layouts, full desktop applications (text editor, photo gallery, CSV workbench, paint, file manager, calculator, TODO board), and headless twins.
- **Comprehensive documentation:** Architecture invariants, widget contracts, tutorials, and cookbook guides in `docs/`.
- **Criterion benchmark suite:** Automated microbenchmarks tracking widget creation throughput, layout computation time, event dispatch latency (60 to 93 ns), and property mutations (26 to 103 ns) against strict PRD budgets.
- **Accessibility architecture:** All 34 widget kinds mapped to standardized accessible roles (`AccessibleRole`, `AccessibilitySpec`), with active bindings to Windows UI Automation, GTK AT-SPI, and macOS NSAccessibility.
- **Automated visual regression testing:** `scripts/visual_regression.py` running 64-bit pHash-DCT and dimension gates in CI against committed baselines.
- **Strict safety posture:** Two bounded `unsafe` blocks in core library code (raw-window-handle interop in `window_handle.rs`), isolated FFI boundaries in backend crates, and typed `GuiResult<T>` error propagation.

## Known Boundaries & Roadmap

Maintaining technical credibility requires being explicit about current limitations and active roadmap items:

- **Screen reader automated daemon CI:** Although accessible roles and properties are mapped across all 34 widget kinds and exposed via native OS accessibility trees, automated end-to-end testing with active third-party screen reader daemons (such as JAWS, NVDA, or Orca) in headless CI pipelines remains in active development.
- **Advanced control inline editors:** While the PropertyGrid model features a typed property arena and two-phase transactional editing, the full suite of in-place native editing controls (embedded text inputs, color swatches, dropdowns, and modal triggers inside cells) is on the roadmap.
- **Rich code editing (StyledText):** A code editor control with line numbers, gutter annotations, and syntax highlighting hooks is planned as part of the advanced-controls roadmap.
- **Optional embedded WebView:** An opt-in webview container for hybrid scenarios (such as rendering external HTML documentation or OAuth flows) without forcing the rest of the application into a web runtime.

## Getting Started

To evaluate `native-gui`, start by running one of the platform examples or exploring the starter template.

Run a native button example on Windows:

```powershell
cargo run -p native-gui-examples --example gui_widget_button --features windows-backend
```

Run the same example on Linux:

```bash
cargo run -p native-gui-examples --example gui_widget_button --features gtk-backend
```

Run the example on macOS:

```bash
cargo run -p native-gui-examples --example gui_widget_button --features cocoa-backend
```

Run the example headlessly on any platform using the Mock backend:

```bash
cargo run -p native-gui-examples --example gui_widget_button
```

To create a new project, copy the `starter-template/` directory, which provides a turnkey `main.rs` using `app::run` with automatic fallback to `MockBackend` when building without native OS flags. For practical walk-throughs, consult the guides in `docs/guides/tutorial.md` and `docs/guides/cookbook.md`.
