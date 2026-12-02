# Native GUI

<img align="right" src="docs/screenshots/brand/mark.svg" width="96" alt="Native GUI mark">

[![CI](https://github.com/chrisliebert/native-gui-rs/actions/workflows/ci.yml/badge.svg)](https://github.com/chrisliebert/native-gui-rs/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![Source: GitHub](https://img.shields.io/badge/source-GitHub-blue.svg)](https://github.com/chrisliebert/native-gui-rs)

**Write once. Ship native. Test anywhere.** A cross-platform Rust desktop GUI toolkit built on genuine OS controls (`Win32`, `macOS Cocoa / AppKit`, and `Linux GTK4`) — plus `Web`, `TUI`, and a headless `Mock` backend for deterministic CI testing.

<p align="center">
  <a href="docs/screenshots/comparisons/showcase_hero.png">
    <img src="docs/screenshots/comparisons/showcase_hero.png" alt="Native GUI: one Rust codebase across Windows 11 Win32, macOS Cocoa, and Linux GTK4" width="100%">
  </a>
  <br>
  <em>Same Rust app (<a href="apps/native-gui-examples/examples/gui_todo_board.rs"><code>gui_todo_board.rs</code></a>) running with native Windows 11 (Win32), macOS 27 (Cocoa / AppKit), and Linux (GTK4) controls — browse <a href="docs/screenshot-gallery.md">75+ examples in the Screenshot Gallery</a>.</em>
</p>

## Startup, memory and size, measured

<table>
<tr>
<td width="50%" valign="top">
<a href="BENCHMARKS.md"><img src="docs/visualizations/comparison-time-to-first-window.svg" alt="Median time to first window on Windows 11 x64 and ARM64: native-gui 12.5 / 14.1 ms, Electron 90.4 / 93.7 ms, egui 137.1 / 115.0 ms, Slint 148.3 / 286.6 ms, Tauri page loaded 204.7 / 253.5 ms, GPUI 335.2 / 136.6 ms, iced 473.6 / 348.1 ms" width="100%"></a>
<br>A <code>native-gui</code> window shows its real controls <b>12.5 ms</b> after launch on x64 and <b>14.1 ms</b> on ARM64. Electron takes 90.4 / 93.7 ms, egui 137.1 / 115.0 ms, Slint 148.3 / 286.6 ms, GPUI 335.2 / 136.6 ms, iced 473.6 / 348.1 ms, and Tauri's window stays blank until its page loads at 204.7 / 253.5 ms.
</td>
<td width="50%" valign="top">
<a href="BENCHMARKS.md"><img src="docs/visualizations/grid-render-time.svg" alt="Time until a populated 500 or 5,000-row data grid is on screen on Windows 11 x64: native-gui 88.2 and 88.7 ms, the others 194.9 to 675.2 ms" width="100%"></a>
<br>Load a 5,000-row data grid on x64 and <code>native-gui</code> has it on screen in <b>88.7 ms</b> using <b>16.1 MiB</b>. The next fastest, Slint, needs 205.4 ms, and the next leanest, GPUI, uses 61.5 MiB. On ARM64 it takes 78.4 ms and 20.7 MiB, and scrolls at 60 fps with no dropped frames. The release exe is 1.19 MiB on x64 (1.03 MiB on ARM64).
</td>
</tr>
</table>

<sub>Release builds on Windows 11 (x64 Core i9-12900KS and ARM64 Snapdragon X Elite, for bare-window startup and the data grid), medians of 31 launches. See <a href="BENCHMARKS.md">BENCHMARKS.md</a> for every chart, the full method, and the spots where other toolkits come out ahead. Benchmark figures measured on: Windows 11 Pro x64 — Intel Core i9-12900KS (16 cores / 24 threads) · 32 GB DDR5-4800 · NVIDIA GeForce RTX 3090 Ti · Samsung SSD 980 PRO 2TB (NVMe) · build 26300.10075 · Rust 1.97.1 · run 2026-11-30; Windows 11 Home ARM64 — Snapdragon X Elite X1E78100 (12 cores / 12 threads) · 32 GB LPDDR5-8448 · Qualcomm Adreno X1-85 GPU · Micron NVMe · build 26300.9974 · Rust 1.97.1 · run 2026-11-30. Release builds, 31 launches per framework after 3 warm-ups. The same bare-window protocol was also run on macOS 27 (MacBook Air M4) on 2026-11-30; see <a href="BENCHMARKS.md">BENCHMARKS.md</a> and <a href="docs/benchmarks/comparison-macos.md">comparison-macos.md</a>. Those cells are not comparable with the Windows figures.</sub>

## Same code, three native systems

<table>
<tr>
<td width="50%" valign="top">
<a href="docs/screenshots/comparisons/showcase_controls_lab.png"><img src="docs/screenshots/comparisons/showcase_controls_lab.png" alt="Native Controls Lab on Windows Win32, macOS Cocoa, and Linux GTK4" width="100%"></a>
<br><sub><b>Controls Lab:</b> 30+ core widgets, each drawn by the OS toolkit. Source: <a href="apps/native-gui-examples/examples/gui_controls_lab.rs"><code>gui_controls_lab.rs</code></a> (headless twin: <a href="apps/native-gui-examples/examples/mock_controls_lab.rs"><code>mock_controls_lab.rs</code></a>).</sub>
</td>
<td width="50%" valign="top">
<a href="docs/screenshots/comparisons/showcase_csv_editor.png"><img src="docs/screenshots/comparisons/showcase_csv_editor.png" alt="CSV Workbench on Windows Win32, macOS Cocoa, and Linux GTK4" width="100%"></a>
<br><sub><b>CSV Workbench:</b> data grid, inline editing, formulas, menus and file dialogs. Source: <a href="apps/native-gui-examples/examples/gui_csv_editor.rs"><code>gui_csv_editor.rs</code></a> (headless twin: <a href="apps/native-gui-examples/examples/mock_csv_editor.rs"><code>mock_csv_editor.rs</code></a>).</sub>
</td>
</tr>
</table>

<p align="center">
  👉 <strong>All 75+ runnable examples and widgets are in the <a href="docs/screenshot-gallery.md">Screenshot Gallery</a></strong> (Windows, macOS, Linux, Web, and TUI).
</p>

---

If you are building a desktop app in Rust, you should not have to choose between a webview shell and a custom-drawn imitation of the operating system. `native-gui` gives you a shared widget model while leaving rendering and interaction to the genuine native backend.

### What is Native GUI? (in 10 seconds)

- ⚡ **Zero-IPC, direct-FFI native controls:** No webview shell, no embedded browser runtime, and no asynchronous IPC serialization bridge. Your application invokes native platform controls (`user32.dll` on Windows, GTK4 on Linux, AppKit on macOS via modern `objc2`) directly via in-process FFI, for real OS look-and-feel and a small memory footprint. A bare window uses an 11.8 MiB working set and shows up 12.5 ms after launch on x64 (**14.1 ms** and 16.2 MiB on ARM64), against 24.5 MiB (330.4 MiB with its WebView2 processes) and 18.2 ms for a bare Tauri 2 window on x64, whose page loads at 204.7 ms (253.5 ms on ARM64) ([x64 comparison](docs/benchmarks/comparison.md), [ARM64 comparison](docs/benchmarks/comparison-arm64.md)). On macOS the same protocol shows a usable window in 137.9 ms with a 16.11 MiB footprint, at the measured Cocoa / AppKit launch floor (a minimal Swift `NSWindow` `Floor.app` is 128.4 ms on the same helper) ([macOS comparison](docs/benchmarks/comparison-macos.md)). On Linux (GTK4 on X11, same x64 machine, CPU locked at its top turbo clocks) it shows in 102.4 ms, near the measured GTK4 launch floor (a plain C GTK4 window is 93.0 ms on the same helper), against a blank Tauri window at 68.1 ms whose page loads at 857.7 ms; with the opt-in software renderer it shows in 21.2 ms against Tauri's 50.3 ms in the same run ([Linux comparison](docs/benchmarks/comparison-linux.md)). In a 5,000-row grid on x64 an F2 edit shows on screen one display frame (16 ms) later ([data-grid comparison](docs/benchmarks/data-grid-comparison.md)).
- 🎨 **Genuine OS controls:** Win32, GTK4, and Cocoa own control rendering, system font rasterization (Segoe UI, SF Pro, Cantarell), keyboard navigation, IME composition, system menus, native dialogs, and platform accessibility (MSAA/UI Automation, NSAccessibility, AT-SPI2). Not an imitation canvas engine.
- 🔍 **Sharp on high-DPI screens:** Windows, layout, fonts, icons, and canvases scale with the display: 125%, 150%, and 200% on Windows (including when the scale changes while the app is open), Retina on macOS, scale 2 on GTK4, and 2x browsers on the web backend. See the [High-DPI guide](docs/guides/high-dpi.md) for side-by-side screenshots and what your app needs to do.
- 🧪 **Deterministic headless UI testing in CI:** The built-in `Mock` backend provides a complete, zero-GUI widget graph for deterministic UI testing in CI without a display server, virtual framebuffer (`Xvfb`), or GPU drivers. Test full application workflows, widget hierarchies, layouts, and state transitions in standard `cargo test` runs.
- 🚀 **Compact binary & lean footprint:** The bare-window example is a **1.19 MiB** exe with the default release profile on Windows x64 (1.03 MiB on ARM64), and about **0.9 MB** with the size-optimized `release-small` profile (Linux GTK4, tools/size-probe 2026-10-03 baseline). That is small enough for lightweight system utilities and background tools.
- 🪟 **Native GPU boundary:** `VulkanCanvas` provides a host surface for Vulkan rendering beside ordinary controls on supported Win32 and GTK4 lanes; `MetalCanvas` provides a native Apple Metal (`CAMetalLayer`) surface on macOS. Applications can discover capabilities and fall back when a surface isn't available.
- 📜 **MIT Licensed:** No dual licensing and no commercial-use restrictions.

---

### Supported Backends

It provides one shared desktop widget API backed by each platform's native controls:

- 🪟 **Windows** — real Win32 controls via `windows-rs` (`user32.dll` / `comctl32.dll`)
- 🍎 **macOS** — real Cocoa / AppKit controls via modern `objc2` with Apple Silicon support, Metal graphics surface, and native window decorations (see [macOS platform docs](docs/guides/macos-cocoa.md))
- 🐧 **Linux** — real GTK4 controls via `gtk4-rs` with Vulkan surface support (Wayland and X11)
- 🧪 **Mock** — a headless, zero-GUI backend for deterministic tests and CI without a display server
- 🌐 **Web** — WebAssembly / HTML5 DOM backend (`native-gui-web`)
- 🖥️ **TUI** — headless cell-grid terminal backend (`native-gui-tui`)

📸 **See it running:** the [Screenshot Gallery](docs/screenshot-gallery.md) is the visual comparison gallery covering every application, demonstration, and widget across the Windows, Linux, macOS, Web, and TUI lanes.

---

## 1-Minute Quickstart

### Quick Code Preview

A minimal native desktop application:

```rust,no_run
use native_gui::prelude::*;

#[derive(Default)]
struct HelloApp {
    clicks: u32,
    label: Option<WidgetId>,
    button: Option<WidgetId>,
}

impl<B: Backend> App<B> for HelloApp {
    fn build(&mut self, ui: &mut Ui<B>) -> GuiResult<WidgetId> {
        let window = ui.create(WidgetKind::Window, Some("Hello Native GUI"))?;
        let container = ui.create(WidgetKind::Container, None)?;
        let label = ui.create(WidgetKind::Label, Some("Clicks: 0"))?;
        let button = ui.create(WidgetKind::Button, Some("Click Me!"))?;

        ui.set_container_direction(container, ContainerDirection::Vertical)?;
        ui.set_container_padding(container, 16)?;
        ui.set_container_gap(container, 8)?;
        ui.attach(window, container)?;
        ui.attach(container, label)?;
        ui.attach(container, button)?;
        self.label = Some(label);
        self.button = Some(button);
        Ok(window)
    }

    fn update(&mut self, ui: &mut Ui<B>, event: UiEvent) -> GuiResult<AppFlow> {
        if let UiEvent::Clicked { widget_id } = event {
            if Some(widget_id) == self.button {
                self.clicks += 1;
                if let Some(label) = self.label {
                    ui.set_text(label, &format!("Clicks: {}", self.clicks))?;
                }
            }
        }
        Ok(AppFlow::Continue)
    }
}

fn main() -> GuiResult<()> {
    app::run("My Native App", HelloApp::default())
}
```

### Deterministic Headless Testing (No Display Server Needed!)

Test complete UI flows, button clicks, and state transitions headlessly in CI with millisecond runtimes:

```rust
use native_gui::backend::mock::MockBackend;
use native_gui::prelude::*;

// Use MockBackend — zero display server, zero GPU, runs anywhere!
let mut ui = Ui::new(MockBackend::default());
let btn = ui.create(WidgetKind::Button, Some("Submit"))?;

// Verify initial state
assert_eq!(ui.text(btn)?, "Submit");

// Simulate native click and verify dispatched event
ui.backend_mut().push_event(UiEvent::Clicked { widget_id: btn });
let mut clicked = false;
ui.dispatch_events(|event| {
    if event == (UiEvent::Clicked { widget_id: btn }) {
        clicked = true;
    }
})?;
assert!(clicked);
# Ok::<(), native_gui::GuiError>(())
```

### Add to Your Project

```bash
cargo add native-gui@1.0
```

> **Not on crates.io yet.** The 1.0 release has not been published. Until it is, add the git dependency instead: `cargo add native-gui --git https://github.com/chrisliebert/native-gui-rs`.

`Cargo.lock` records the resolved version (or, for the git dependency, the commit) for reproducible builds. Enable the matching native backend feature when you are ready to open a window.

Defaults select `full`, including Mock and the optional core modules. For a lean consumer, use `--no-default-features` and select a backend explicitly (`mock`, `gtk`, `win32`, or `cocoa`) plus only the modules you use, such as `routes` or `bindings`. Serde support, including JSON window-state persistence, is opt-in through the `serde` feature (`--features serde`); it is not part of the default dependency graph. No native backend is enabled by default.

### Run Your First Native App

Run the flagship **TODO Board** application shown in the showcase above:

macOS:
```bash
cargo run --features cocoa-backend --example gui_todo_board
```

Linux:
```bash
cargo run --features gtk-backend --example gui_todo_board
```

Windows:
```bash
cargo run --features windows-backend --example gui_todo_board
```

Or explore individual widget primitives (e.g. `gui_widget_button`, `gui_controls_lab`), or browse them all at once with the **Example Browser**:

```bash
cargo run --features <backend-feature> --example gui_example_browser
```

### Visual GUI Builder Tool

<p align="center">
  <a href="docs/screenshots/comparisons/showcase_builder.png">
    <img src="docs/screenshots/comparisons/showcase_builder.png" alt="Visual GUI Builder on Windows Win32, macOS Cocoa, and Linux GTK4" width="100%">
  </a>
  <br>
  <em>Visual WYSIWYG builder with drag-and-drop hierarchy, live property inspector, and native code export running on Windows 11, macOS 27, and Linux GTK4.</em>
</p>

You can run the WYSIWYG builder directly from the repo, or install it globally to use anywhere.

Install globally:
```bash
# macOS:
cargo install --path apps/native-gui-builder --features cocoa-backend
# Linux:
cargo install --path apps/native-gui-builder --features gtk-backend
# Windows:
cargo install --path apps/native-gui-builder --features windows-backend
```

Run from source:
```bash
cargo run -p native-gui-builder --features <cocoa-backend|gtk-backend|windows-backend> --bin native-gui-builder
```

The designer's **File > Export Rust source** and **Export runnable project** actions validate the current design, preview destination files and capability diagnostics, and refuse collisions. Generated projects use an explicit local checkout dependency, build/run on Mock by default, and never execute commands as part of export. See the [designer export guide](docs/guides/designer-export.md) for native backend selection and details.

### Follow the Tutorial & Docs

- Follow the step-by-step [Tutorial](docs/guides/tutorial.md).
- Start the [Example Browser](docs/README.md#try-native-gui-before-building-run-the-example-browser) to explore all examples.
- Consult the [testing matrix](docs/quality/testing-matrix.md) and [claim-to-evidence ledger](docs/quality/claim-evidence-ledger.md) to inspect verified runtime evidence.

---

## Architecture & State Management

`native-gui` keeps the entire widget model backend-agnostic: applications build a widget graph through `Ui<B: Backend>`, each backend translates that graph into genuine platform controls, and native events are normalized back into typed `UiEvent`s.

### Reactive State Management & Data Flow

Native GUI uses an explicit, unidirectional data flow that avoids the memory overhead, compilation cost, and complexity of external reactive frameworks, virtual DOM diffing, or heavy UI macros. State is owned cleanly in standard Rust types, updated via events or reactive signals, and synchronized with platform controls across thread boundaries.

```mermaid
flowchart LR
    subgraph UI_THREAD["Main UI Thread"]
        LOOP["Event Loop\n(run_until_closed / dispatch_events)"]
        STATE["Application State\n(Plain Structs / Signal&lt;T&gt;)"]
        UI_OBJ["Ui&lt;B: Backend&gt;\n(Widget Graph)"]
        OS_WIDGETS["Native Controls\n(Win32 / GTK4 / AppKit)"]
    end

    subgraph WORKERS["Background Workers"]
        TASK["Async Task / Worker Thread"]
        PROXY["UiProxy\n(Send + Clone)"]
    end

    OS_WIDGETS -->|"OS input (clicks, typing)"| LOOP
    LOOP -->|"UiEvent::Clicked / TextChanged"| STATE
    STATE -->|"Direct setters (ui.set_text, etc.)"| UI_OBJ
    UI_OBJ -->|"FFI widget update"| OS_WIDGETS
    TASK -->|"proxy.set_text() / proxy.progress()"| PROXY
    PROXY -->|"FIFO bounded command queue"| LOOP
```

1. **Unidirectional Event Loop**:
   Applications run on the main OS thread using `ui.run_until_closed` (blocking) or `ui.dispatch_events` (non-blocking). When a user interacts with a control (e.g. clicking a button or typing into a field), the native OS toolkit invokes internal callbacks, which the backend normalizes into a typed `UiEvent`. Your event handler inspects the event, mutates your application state, and updates widgets using direct `Ui` setters (`ui.set_text`, `ui.set_value`, `ui.set_enabled`, `ui.set_visible`).

2. **Lightweight Reactive Signals (`Signal<T>`)**:
   For scenarios where direct setter calls become repetitive, Native GUI provides a lightweight reactive primitive: `Signal<T>` (`native_gui::state::Signal`).
   - A `Signal<T>` encapsulates a reactive value and executes registered listeners synchronously when mutated.
   - Listeners can directly update widgets via `UiProxy` or `Ui` setters.
   - Zero macro boilerplate: no complex code generation or hidden runtimes.

   ```rust
   use native_gui::backend::mock::MockBackend;
   use native_gui::state::Signal;
   use native_gui::{Ui, WidgetKind};

   let mut ui = Ui::new(MockBackend::default());
   let counter_label = ui.create(WidgetKind::Label, Some("Count: 0"))?;

   // 1. Define a reactive signal
   let counter = Signal::new(0i32);

   // 2. Subscribe a listener that synchronizes the UI
   let proxy = ui.task_proxy();
   counter.subscribe(move |count| {
       let _ = proxy.set_text(counter_label, format!("Count: {}", count));
   });

   // 3. Mutating the signal queues the UI update cleanly
   counter.set(42);
   # Ok::<(), native_gui::GuiError>(())
   ```

3. **Thread-Safe Background Workers (`UiProxy`)**:
   Operating systems strictly mandate that UI widgets must only be mutated from the main application thread. Native GUI enforces this platform safety through `UiProxy`:
   - `ui.task_proxy()` returns a cloneable, thread-safe (`Send + Sync`) proxy handle.
   - Background threads, worker pools, or asynchronous tasks post commands (`set_text`, `set_value`, `set_enabled`, `set_visible`, `progress`) into a bounded FIFO command queue without blocking the UI or taking locks.
   - On every tick of the event loop (`wait_event`, `poll_event`, or `dispatch_events`), `Ui` automatically drains the queued commands on the main thread and applies them directly to the native controls.
   - Post operations return `Result<(), TaskSendError>` to allow graceful handling if a queue fills or a worker outlives window teardown.

4. **Zero-Framework Determinism**:
   Because state management relies strictly on plain Rust semantics (functions, closures, standard channels, and signals), complete state flows and UI transitions can be verified headlessly using the `MockBackend` inside standard `cargo test` unit tests in milliseconds—with zero virtual display servers, browsers, or GPU dependencies.

### Layered Architecture

```mermaid
flowchart TB
    subgraph APP["Applications and examples"]
        CORE["Shared app core - apps/native-gui-examples/examples/common/*.rs"]
        GUI["Native entry points - gui_* examples"]
        MOCKX["Headless entry points - mock_* walkthroughs"]
    end

    subgraph API["Shared, backend-agnostic model - crates/native-gui-core/src/"]
        UI["Ui&lt;B: Backend&gt; - widget graph, callbacks, clipboard"]
        MODEL["WidgetKind / WidgetSpec / WidgetId / Color"]
        EVENTS["UiEvent + dispatch_events / run_until_closed"]
        MENUS["Menus - MenuId / MenuItemId"]
        LAYOUT["declarative.rs + layout engine"]
        STATE["state.rs - reactive signals (Signal&lt;T&gt;)"]
    end

    SEAM{{"Backend trait - the only platform seam"}}

    subgraph BACKENDS["Backends - crates/"]
        MOCKB["MockBackend - always compiled, headless widget graph"]
        GTKB["GtkBackend - Linux + gtk-backend feature"]
        WINB["Win32Backend - Windows + windows-backend feature"]
        COCOAB["macos_cocoa - macOS + cocoa-backend"]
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

Key types:

- `Ui<B: Backend>` is the cross-platform UI builder/manager.
- `Backend` defines native widget operations, while the current desktop backends also provide event polling and blocking `wait_event` for `Ui::run_until_closed`.
- Native backends:
  - `backend::linux_gtk::GtkBackend` (Linux + `gtk-backend` feature)
  - `backend::windows_win32::Win32Backend` (Windows + `windows-backend` feature)
  - `backend::macos_cocoa::MacosBackend` (macOS + `cocoa-backend` feature, via modern `objc2`)
- `backend::mock::MockBackend` is used for tests and no-GUI examples.

### Backends Are Selected at Compile Time

One shared source tree and one shared widget API compile down to whichever backend the target OS and enabled features allow — examples pick theirs in `apps/native-gui-examples/examples/common/platform_backend.rs`. No native backend is enabled by default, so `cargo check --examples` passes on every platform and only the `Mock` backend is compiled for tests; the macOS module additionally needs `target_os = macos` plus `cocoa-backend`.

```mermaid
flowchart TD
    SRC["One example source - apps/native-gui-examples/examples/gui_widget_button.rs"]
    SRC --> GATE{"platform_backend.rs cfg gate"}

    GATE -->|target_os = windows + windows-backend| WIN["Win32Backend - real Win32 controls"]
    GATE -->|target_os = linux + gtk-backend| GTK["GtkBackend - real GTK4 controls"]
    GATE -->|target_os = macos + cocoa-backend| COCOA["MacosBackend - real AppKit controls"]
    GATE -->|no matching native backend| FB["Fallback main() - the example still compiles under cargo check"]

    LIB["backend crates (crates/*/src/)"]
    LIB --> MOCK["MockBackend - always compiled, headless widget graph on every target"]
    LIB --> MAC["macos_cocoa - macOS + cocoa-backend, AppKit controls"]
    MOCK --> TESTS["cargo test / cargo nextest run --profile ci"]
```

### Event Lifecycle

Native callbacks are normalized into `UiEvent`s by the backend, then drained by `Ui::dispatch_events` (non-blocking) or `Ui::run_until_closed` (blocking until `WindowClosed`). Before invoking your handler, dispatch updates focus state, recomputes registered layout roots on resize, and runs registered callbacks.

```mermaid
sequenceDiagram
    autonumber
    participant App as App / example
    participant Ui as Ui&lt;B&gt;
    participant Be as Backend impl
    participant Os as Native control

    App->>Ui: create(WidgetKind::Button, "Press")
    Ui->>Be: create_widget(WidgetSpec)
    Be->>Os: construct native control
    Ui-->>App: WidgetId
    App->>Ui: attach(...) / show(window)
    App->>Ui: register callbacks (on_window_close, on_menu_item_selected)

    Note over Os: User clicks the control
    Os->>Be: WM_COMMAND (BN_CLICKED) / "clicked" signal
    Be->>Be: normalize to UiEvent and queue it

    App->>Ui: dispatch_events(handler) or run_until_closed(handler)
    Ui->>Be: poll_event() / wait_event()
    Be-->>Ui: UiEvent::Clicked
    Ui->>Ui: dispatch_event - recompute layout on resize, then run callbacks
    Ui-->>App: handler(event)
```

### Recommended App Structure

App examples follow the same pattern: keep state, layout, persistence, and rendering in a backend-agnostic core, then give it a thin native entry point and a headless twin. Both entry points drive the same `Ui` API; only the backend type differs.

```mermaid
flowchart TB
    GUI["gui_&lt;name&gt;.rs - native entry point<br/>make_backend + native event loop"]
    MOCK["mock_&lt;name&gt;.rs - headless twin<br/>MockBackend + scripted interaction"]
    CORE["Shared app core - apps/native-gui-examples/examples/common/&lt;name&gt;.rs<br/>widget tree, layout, persistence, rendering"]
    UI["Ui&lt;B: Backend&gt; - backend-agnostic"]
    BE["Concrete backend - GtkBackend / Win32Backend / MockBackend"]

    GUI --> CORE
    MOCK --> CORE
    CORE -->|"create / attach / show / set_* / dispatch_events"| UI
    UI -->|"constructed with"| BE
```

---

## Native Controls & Capabilities

- **Deterministic headless Mock backend:** Built-in headless backend for deterministic UI testing in CI without a display server. Test widgets, layouts, menus, and event flows with zero display dependencies.
- Shared widget model (34 kinds: `Window`, `Container`, `Label`, `Button`, `RadioButton`, `Slider`, `SpinBox`, `Separator`, `GroupBox`, `Tabs`, `Image`, `DatePicker`, `LinkLabel`, `ListView`, `TreeView`, `SplitPane`, `FileChooserDialog`, `AlertDialog`, `TextInput`, `TextArea`, `VulkanCanvas`, `MetalCanvas`, `Checkbox`, `ComboBox`, `MultiSelect`, `ProgressBar`, `DataList`, `DataGrid`, `Canvas`, `ColorDialog`, `FontDialog`, `Toolbar`, `Calendar`, `RichText`)
- Shared event model (`UiEvent`) with polling and dispatch
- Window callbacks (`on_window_close`, `on_window_resize`)
- Native menu APIs with selection callbacks
- Container direction control (`Vertical` / `Horizontal`)
- Container scroll control (`set_container_scroll` for vertical/horizontal scroll)
- Dialog widget APIs (`FileChooserDialog`, `AlertDialog`, `set_alert_level`)
- Portable colour picker (`ColorDialog`): shared RGBA model, `ColorDialogData` preferences, live `ColorChanged` preview and `ColorSelected` accept/cancel events, deterministic Mock injection; native on Cocoa (`NSColorPanel`) with unified multi-backend data structures
- Portable font picker (`FontDialog`): shared `FontDescriptor`/`FontEffects` model, clamped size ranges, live `FontChanged` preview, `FontSelected` accept/cancel and `HelpRequested` events, deterministic Mock injection; native on Cocoa (`NSFontPanel`)
- Portable toolbar (`Toolbar`): stable `ToolId`s that survive rebuilds, separators, art-provider tool icons via `IconRole` (`IconAndText`/`IconOnly`/`TextOnly` display modes), checkable and exclusive radio tools, `ToolUpdate` patches, silent programmatic `set_tool_state`, and `ToolActivated`/`ToolToggled`/`ToolDropdown`/`ToolHovered`/`ToolContext` events with deterministic Mock injection — native Win32, GTK4, and Cocoa compositions
- Button art: `Ui::set_icon(widget_id, Some(IconRole))` renders a stock-art role beside a `Button` or `FileChooserDialog` label on supported backends (GTK child composition, Win32 `Button_SetImageList`, Cocoa `NSButton.image`)
- Data widget content APIs (`set_data_list_items`, `set_data_grid_rows`)
- Clipboard APIs for data widgets (`copy_to_clipboard`, `paste_from_clipboard`)

### Deterministic Headless UI Testing (Mock Backend)

- Test complete UI workflows headlessly in CI without a display server (no Xvfb, Wayland compositor, or virtual screen required).
- The `MockBackend` records widget creation, property mutations, layout allocations, and event dispatches entirely in memory.
- Drive user interactions programmatically (`ui.dispatch_events(...)`, synthetic events, background tasks) and assert widget state synchronously in pure Rust unit tests.
- The same tests run unchanged on Windows, Linux, and macOS in ordinary CI runners.

### Dialog and Picker Widgets

<p align="center">
  <a href="docs/screenshots/comparisons/showcase_dialogs.png">
    <img src="docs/screenshots/comparisons/showcase_dialogs.png" alt="Native System Dialogs on Windows Win32, macOS Cocoa, and Linux GTK4" width="100%">
  </a>
  <br>
  <em>Genuine platform confirmation dialogs with OS-specific layout, button placement, and native styling.</em>
</p>

Native GUI delegates file picking, alerts, color selection, and font choices to genuine platform dialogs:

| Widget | Native OS Implementation | Creation & Configuration | Supported Events |
|---|---|---|---|
| **`FileChooserDialog`** | Win32 `IFileDialog`<br>GTK4 `GtkFileChooserNative`<br>Cocoa `NSOpenPanel` | `ui.create(WidgetKind::FileChooserDialog, Some("Choose file…"))`<br>`ui.set_text(...)` to change button label | `UiEvent::SelectionChanged { selected, index }` |
| **`AlertDialog`** | Win32 `MessageBoxW`<br>GTK4 `GtkAlertDialog`<br>Cocoa `NSAlert` | `ui.create(WidgetKind::AlertDialog, Some("Message"))`<br>`ui.set_alert_level(..., AlertLevel::{Info\|Warning\|Error})` | Native system dialog with severity icon |
| **`ColorDialog`** | Cocoa `NSColorPanel`<br>GTK / Win32 shared data | `ui.create(WidgetKind::ColorDialog, Some("Pick colour…"))`<br>`ui.set_color_dialog_data(..., ColorDialogData { .. })` | `UiEvent::ColorChanged { color }`<br>`UiEvent::ColorSelected { color }` |
| **`FontDialog`** | Cocoa `NSFontPanel`<br>GTK / Win32 shared data | `ui.create(WidgetKind::FontDialog, Some("Pick font…"))`<br>`ui.set_font_dialog_data(..., FontDialogData { .. })` | `UiEvent::FontChanged { descriptor }`<br>`UiEvent::FontSelected`<br>`UiEvent::HelpRequested` |

### Toolbars (`Toolbar`)

<p align="center">
  <a href="docs/screenshots/comparisons/showcase_toolbars.png">
    <img src="docs/screenshots/comparisons/showcase_toolbars.png" alt="Portable Toolbars on Windows Win32, macOS Cocoa, and Linux GTK4" width="100%">
  </a>
  <br>
  <em>Native toolbar strips with platform art-provider icons, checkable tools, and responsive layout across Windows 11, macOS 27, and Linux GTK4.</em>
</p>

Portable toolbar strip with art-provider tool icons, toggle/radio states, dropdowns, and native integration (Win32 `TOOLBARCLASSNAME`, GTK4 `Box`, Cocoa `NSToolbar`):

```rust
use native_gui::artprov::IconRole;
use native_gui::backend::mock::MockBackend;
use native_gui::toolbar::{ToolId, ToolSpec, ToolbarItem};
use native_gui::{Ui, WidgetKind};

let mut ui = Ui::new(MockBackend::default());
let toolbar = ui.create(WidgetKind::Toolbar, Some("Main"))?;
ui.set_toolbar_items(toolbar, vec![
    ToolbarItem::Tool(ToolSpec::new(ToolId(1), "New").with_icon(IconRole::New)),
    ToolbarItem::Tool(ToolSpec::new(ToolId(2), "Open").with_icon(IconRole::Open)),
    ToolbarItem::Separator,
    ToolbarItem::Tool(ToolSpec::new(ToolId(3), "Save").with_icon(IconRole::Save)),
])?;
# Ok::<(), native_gui::GuiError>(())
```

- **Events:** `ToolActivated`, `ToolToggled`, `ToolDropdown`, `ToolHovered`, `ToolContext`.
- **Features:** Stable `ToolId`s, art-provider icons (`IconRole`), checkable and exclusive radio groups, dynamic `update_tool` patches, and silent programmatic `set_tool_state`.

### Text Input Choices

<p align="center">
  <a href="docs/screenshots/comparisons/showcase_text_inputs.png">
    <img src="docs/screenshots/comparisons/showcase_text_inputs.png" alt="Native Text Editing on Windows Win32, macOS Cocoa, and Linux GTK4" width="100%">
  </a>
  <br>
  <em>Genuine native text editor controls with line wrapping, selection, and undo history across Windows 11, macOS 27, and Linux GTK4.</em>
</p>

- Use `TextInput` for single-line values (short fields and compact forms).
- Use `TextArea` for multiline editing with word wrap (notes, descriptions, and longer text).
- Use `RichText` for styled documents with inline formatting runs (`TextRun`), links, and in-flow images.
- All are updated with `Ui::set_text(...)` and emit `UiEvent::TextChanged`.

### GPU Graphics: Vulkan and Metal Canvases

<p align="center">
  <a href="docs/screenshots/comparisons/showcase_gpu_canvas.png">
    <img src="docs/screenshots/comparisons/showcase_gpu_canvas.png" alt="Hardware-Accelerated GPU Canvases on Windows Win32, macOS Cocoa, and Linux GTK4" width="100%">
  </a>
  <br>
  <em>Embedded GPU surfaces rendering 3D viewports natively (Vulkan on Windows/Linux, Metal on macOS) inside standard application windows.</em>
</p>

Native GUI can host GPU viewports inside native window layouts:

- **`VulkanCanvas`**: Provides a host surface for Vulkan rendering on supported Win32 and GTK4 platforms. Sized with `Ui::set_size(...)` and attached to normal containers or windows.
  - Native host handle information is retrieved via `Ui::vulkan_canvas_handle(widget_id)`.
  - For Ash surface setup, Wayland/X11/Win32 surface creation, and graceful degradation architecture, see the dedicated [Vulkan Surface Integration Guide](docs/guides/vulkan-surface.md).
  - An animated Vulkan 3D cube demo is available in `apps/native-gui-examples/examples/gui_widget_vulkan_canvas.rs` (run with `--features <backend-feature>,vulkan-demo`).
  - Cocoa does not provide a native Vulkan surface; creating a `VulkanCanvas` on macOS returns `GuiError::UnsupportedCapability("vulkan_surface")`. Applications can discover capabilities dynamically via `Ui::gpu_surface_capabilities()` and configure fallback behavior as described in the [Vulkan surface guide](docs/guides/vulkan-surface.md).
- **`MetalCanvas` (macOS)**: Provides a native Apple Metal (`CAMetalLayer`) host area on macOS (`cocoa` backend).
  - Retrieve native Metal handles with `Ui::metal_canvas_handle(widget_id)` returning `MetalCanvasHandle { ns_view, ca_metal_layer, mtl_device }`.
  - See `apps/native-gui-examples/examples/gui_widget_metal_canvas.rs` and `apps/native-gui-examples/examples/gui_gpu_paint.rs` for real-time 3D Metal rendering.

### Menu Shortcut Formats

Use `Ui::add_menu_item_with_shortcut(menu_id, "Label", Some("Shortcut"))`.

Supported patterns:
- `Ctrl+Q`
- `Ctrl+Shift+S`
- `Alt+F4`
- `F5`

Supported modifiers: `Ctrl`, `Shift`, `Alt`.
Supported keys: letters/numbers, function keys (`F1`..`F24`), and named keys (`Enter`, `Escape`, `Tab`, `Space`, `Delete`).

---

## How Native GUI Compares

| Dimension | **native-gui** | iced | egui | Slint | Tauri | GPUI |
|---|:---:|:---:|:---:|:---:|:---:|:---:|
| **Rendering** | **OS controls**<br>(Win32 / GTK4 / Cocoa) | Own widgets, GPU (wgpu) or software | Immediate mode, GPU | Own widgets: FemtoVG, Skia or software renderer [S1] | **System webview**<br>(web UI) | Own widgets, GPU: DirectX 11, Metal, Vulkan [G1][G2] |
| **Architecture** | **In-process calls**<br>into OS controls | Elm-style, in process | Immediate mode, in process | `.slint` markup compiled to Rust, in process [S1] | **Rust core + web page**<br>(messages over IPC) | Hybrid immediate/retained, in process [G1] |
| **Cross-platform** | Windows, Linux, macOS | ✅ | ✅ | Windows, macOS, Linux, embedded, Android, iOS, web [S2][S3] | ✅ | macOS, Linux, Windows [G1] |
| **Appearance** | **Platform controls**<br>(Win32, GTK4, AppKit) | ≈ own themes | ≈ own style | Fluent, Material, Cupertino or Cosmic look; Qt style draws with Qt [S4] | ❌ web styling | Own styling; no platform controls (not verified) |
| **Headless testing** | ✅ built-in `Mock`<br>(no display server) | ⚠ via test harness | ✅ via egui | ⚠ preliminary testing backend, no pixels [S5] | ❌ needs browser | ⚠ `#[gpui::test]` with simulated input [G1]; display-free runs not verified |
| **GPU canvas** | ✅ **Native GPU surfaces**<br>(Vulkan on Win32/GTK, Metal on Cocoa, WebGL on Web) | ✅ | ✅ | WGPU textures (unstable) or OpenGL under the UI [S6][S7] | ✅ (web) | `canvas` element for custom painting [G3]; raw GPU surface not verified |
| **Binary footprint (measured)** | **1.19 MiB** | 10.30 MiB | 4.02 MiB | 11.35 MiB | 7.88 MiB + WebView2 | 10.16 MiB |

<sub>Binary footprint: the bare-window release exe on x64 (CyberRTX), from <a href="docs/benchmarks/comparison.json">comparison.json</a>; system runtimes (WebView2) not included. x64 (CyberRTX): Core i9-12900KS (16 cores / 24 threads) · 32 GB DDR5-4800 · GeForce RTX 3090 Ti · Samsung SSD 980 PRO 2TB (NVMe) · Windows 11 Pro 26H2, build 26300.10075 · Ultimate Performance power plan · 2560×1440 at 100% scale · Rust 1.97.1 · built from commit 2a181d8e · run 2026-11-30, 12:06–12:10 AM PT · release builds, 31 launches per framework after 3 warm-ups, round-robin, every app launched at Normal priority, as from Explorer. GPUI and Slint cells come from their docs (links below); "not verified" means we could not confirm it there.</sub>

Sources for the GPUI and Slint cells:

- [G1] GPUI README: <https://github.com/zed-industries/zed/blob/main/crates/gpui/README.md>
- [G2] Zed, Windows progress report (DirectX 11 renderer): <https://zed.dev/blog/windows-progress-report>
- [G3] GPUI `canvas` element (0.2.2): <https://docs.rs/gpui/0.2.2/gpui/fn.canvas.html>
- [S1] Slint backends and renderers: <https://docs.slint.dev/latest/docs/slint/guide/backends-and-renderers/backends_and_renderers/>
- [S2] Slint desktop platforms: <https://docs.slint.dev/latest/docs/slint/guide/platforms/desktop/general/>
- [S3] Slint mobile, embedded and web: <https://docs.slint.dev/latest/docs/slint/guide/platforms/mobile/general/>, <https://docs.slint.dev/latest/docs/slint/guide/platforms/embedded/>, <https://docs.slint.dev/latest/docs/slint/guide/platforms/web/>
- [S4] Slint widget styles: <https://docs.slint.dev/latest/docs/slint/reference/std-widgets/style/>
- [S5] Slint testing backend: <https://docs.slint.dev/latest/docs/rust/i_slint_backend_testing/>
- [S6] Slint WGPU integration: <https://docs.slint.dev/latest/docs/rust/slint/wgpu_30/>
- [S7] Slint OpenGL underlay example (rendering notifier): <https://github.com/slint-ui/slint/tree/master/examples/opengl_underlay>

### Key Differentiators

- **Zero-IPC, direct-FFI native control advantage:** Unlike webview wrappers (such as Tauri or Electron) that run application logic in one process and serialize state over an asynchronous IPC bridge to a multi-process browser engine, `native-gui` invokes platform controls directly via in-process FFI (`windows-rs`, `gtk4-rs`, `objc2`). There is zero IPC serialization overhead, zero DOM reconciliation latency, and no background browser process consuming hundreds of megabytes of RAM.
- **Authentic native controls:** Your buttons, text inputs, file dialogs, menus, and scrollbars are genuine OS controls rendered and managed by the operating system, with automatic platform keyboard shortcuts, IME text input, [high-DPI scaling](docs/guides/high-dpi.md), and native accessibility (MSAA/UI Automation on Windows, AT-SPI2 on Linux, NSAccessibility on macOS).
- **Deterministic headless CI testing:** Unlike browser-based frameworks that require heavy headless browser binaries, WebDriver harnesses, or virtual X11 servers (`Xvfb`), `native-gui` applications can run their entire UI suite headlessly via the built-in `MockBackend` in pure Rust `cargo test` runs on standard CI runners in milliseconds.

### Lean & Embeddable

Embedding a GUI into a systems tool, CLI utility, or background daemon should not require shipping a browser engine. `native-gui` binds directly to system libraries (`user32.dll`, GTK4, AppKit) via direct FFI:

- **Compact binary footprint:** The bare-window exe is **1.19 MiB** with the default release profile on Windows x64, and single-window binaries come to about **0.9 MB** (tools/size-probe 2026-10-03 baseline; Linux GTK4 release-small 0.90 MB) with size-optimized release profiles (`opt-level = "s"`, LTO, abort, strip), fitting comfortably inside the `< 2 MB` budget that `scripts/measure_binary_size.sh` checks.
- **Low runtime overhead:** Measured at **11.8 MiB working set** and **12.5 ms** median from launch to first window on x64 (**16.2 MiB** and **14.1 ms** on ARM64; [x64](docs/benchmarks/comparison.md), [ARM64](docs/benchmarks/comparison-arm64.md)), and **16.1 MiB** with a 5,000-row grid on screen on x64 ([data-grid comparison](docs/benchmarks/data-grid-comparison.md)), without a multi-process browser engine or heavyweight canvas backing store.
- **Zero-display headless tests:** `MockBackend` compiles without native GUI libraries, enabling fast deterministic tests in `[dev-dependencies]` with `default-features = false, features = ["mock"]`.

<sub>Measured on CyberRTX (x64): Core i9-12900KS (16 cores / 24 threads) · 32 GB DDR5-4800 · GeForce RTX 3090 Ti · Samsung SSD 980 PRO 2TB (NVMe) · Windows 11 Pro 26H2, build 26300.10075 · Ultimate Performance power plan · 2560×1440 at 100% scale · Rust 1.97.1 · built from commit 2a181d8e · run 2026-11-30, 12:06–12:10 AM PT · release builds, 31 launches per framework after 3 warm-ups, round-robin, every app launched at Normal priority, as from Explorer (grid run: 12:10–12:38 AM PT, same machine and build). ARM64 (YogaCL): Snapdragon X Elite X1E78100 (12 cores / 12 threads) · 32 GB LPDDR5-8448 · Qualcomm Adreno X1-85 GPU · Micron NVMe · Windows 11 Home ARM64 26H2, build 26300.9974 · Rust 1.97.1 · built from commit f90391d4 · run 2026-11-30, 12:55–12:59 AM PT, every app launched at Normal priority, as from Explorer (grid run: 12:59–1:28 AM PT).</sub>

See the complete [Embedding Guide](docs/guides/embedding-native-gui.md) for target-specific `Cargo.toml` examples, recommended release profiles, and feature cost breakdowns.

**The one-liner:** `native-gui` is a shared Rust API for native desktop controls with a headless test backend.

---

## Visual Gallery and Runnable Examples

- **[Screenshot Gallery](docs/screenshot-gallery.md)** — The visual comparison gallery: every application, demonstration, and widget, showing Windows (Win32), Linux (GTK4), macOS (Cocoa), Web (WASM), and TUI (cell grid) captures. Captures represent visual evidence across native and host platforms.
- **Example Browser** (`gui_example_browser`) — a branded, in-app launcher for the whole catalog: filter by Apps/Demos/Widgets or search, read each example's summary and docs, preview its screenshot, then launch it, copy its `cargo run` line, or open its source. Headless twin: `mock_example_browser`.
- **[Examples Index](docs/examples-index.md)** — Text index of every runnable example: native `gui_*` binary, headless `mock_*` twin, source links, and how to run them.
- **[Documentation Map](docs/README.md)** — Central index of all architectural specifications, developer guides, and PRDs.

### Widget Basics

- `gui_multi_widget` — generic multi-widget baseline
- `gui_widget_window`
- `gui_widget_container`
- `gui_widget_container_scroll`
- `gui_widget_container_directions`
- `gui_widget_label`
- `gui_widget_button`
- `gui_widget_radio_button`
- `gui_widget_slider`
- `gui_widget_spin_box`
- `gui_widget_separator`
- `gui_widget_group_box`
- `gui_widget_tabs`
- `gui_widget_image`
- `gui_widget_date_picker`
- `gui_widget_link_label`
- `gui_widget_list_view`
- `gui_widget_tree_view`
- `gui_widget_toolbar`
- `gui_widget_split_pane`
- `gui_widget_file_chooser_dialog`
- `gui_widget_alert_dialog`
- `gui_widget_text_input`
- `gui_widget_text_area`
- `gui_widget_checkbox`
- `gui_widget_combo_box`
- `gui_widget_progress_bar`
- `gui_spin_control` — checkbox + speed selector control pattern

### Data Widgets

- `gui_widget_data_list`
- `gui_widget_data_grid`

### Rendering / Graphics

- `gui_widget_vulkan_canvas`
  - Real Vulkan path: `cargo run --features <backend-feature>,vulkan-demo --example gui_widget_vulkan_canvas`
- `gui_widget_metal_canvas`
- `gui_gpu_paint`

### Events and Menus

- `gui_event_dispatch`
- `gui_menu_example`

### App-Style Demos

- `gui_markdown_editor` — native Markdown word processor (WordPad-style with `.md` native format): live-rendered Typora/Obsidian-style preview, drag-and-drop of files, URLs, and text, clipboard image pasting into `assets/`, ArtProvider toolbar icons, multi-level undo/redo, and table formatting. Headless twin: `mock_markdown_editor`.
- `gui_calculator`
- `gui_text_editor` — minimal text editor (backend-agnostic document core, File/Edit menus, open/save, undo/redo, find & replace, recent files). Headless twin: `mock_text_editor`.
- `gui_todo_board` — kanban TODO board (To Do / In Progress / Done) built as the project-template starting point: backend-agnostic app core, JSON persistence, native menus, progress tracking. Headless coverage via Mock backend tests.
- `gui_file_manager` — cross-platform file manager built entirely on the shared widget API (browse, open, copy/move, trash, filter, places, status bar). PRD: `docs/prds/prd-file-manager.md`; headless twin: `mock_file_manager`.
- `gui_wysiwyg_editor` — WYSIWYG visual designer shell (grouped palette, retained Canvas grid, click-to-place widgets, hit-test selection, inspector, undo/redo, live preview) built on the library itself; versioned `.native-gui-design.json` round-trip. Headless twin: `mock_wysiwyg_editor`.
- `gui_controls_lab` — searchable, categorized browser of every portable widget kind with a live preview, inspector controls (text/value/enabled/visible), and an event log. Headless twin: `mock_controls_lab`.
- `gui_preferences` — tabbed preferences dialog (General/Editor/Advanced) with a collapsible advanced section, per-field validation, dirty tracking, and versioned atomic persistence under `Ui::app_data_dir()`. Headless twin: `mock_preferences`.
- `gui_wizard` — composition-only setup wizard (no `WidgetKind::Wizard`): per-page validation, blocked forward navigation, conditional routing that skips billing for a free plan, Back mirroring the same route, and a review page whose commit finishes the flow with a masked summary. Headless twin: `mock_wizard`.
- `gui_calendar_planner` — DatePicker-driven appointment planner with validated add/edit flows, stable duplicate-title selection, and versioned atomic persistence. Headless twin: `mock_calendar_planner`.
- `gui_spreadsheet` — editable sheet on the DataGrid inline editors (`GridCellEditor`/`GridCellAttr`): text, number, and checkbox cells, Enter-commit/Escape-cancel, per-cell header and totals formatting, and derived row/grand totals. Headless twin: `mock_spreadsheet`.
- `gui_folder_watcher` — a worker thread streams debounced filesystem changes (added/removed/modified) into a live log through `UiProxy`, with pause/resume, event coalescing, and stale rejection after teardown; the std-only poller keeps the crate dependency-free. Headless twin: `mock_folder_watcher`.
- `gui_download_manager` — HTTP downloads on a worker thread through `UiProxy`: byte/percent progress, cancel (the partial file is removed) and retry, and a persisted completed-downloads list; a std-only local demo server serves three paced files (the example-level client builds without TLS). Headless twin: `mock_download_manager`.
- `gui_socket_chat` — event-driven TCP chat against an in-process std echo server: socket reads and the UI outbox are drained on one worker loop into a transcript through `UiProxy`, with connection status, Disconnect, and Reconnect over a transcript that survives the session. Headless twin: `mock_socket_chat`.
- `gui_drawing_board` — raster drawing editor: toolbar tools with keyboard shortcuts, brush size, a 16-color palette, pointer drawing on a retained Canvas surface with undo/redo, Save/Save As through the in-window prompt, and the unsaved-changes close guard. Headless twin: `mock_drawing_board`.
- `gui_photo_gallery` — keyboard-first photo lighttable: paged thumbnail grid with search/filters/sorts, star ratings and favorites persisted under `Ui::app_data_dir()`, a full-area viewer (fit/1:1), a slideshow, and a live inspector; `NATIVE_GUI_GALLERY_SELF_DEMO=viewer|slideshow` opens the panes for capture tooling. Headless twin: `mock_photo_gallery`.
- `gui_background_tasks` — worker threads report progress through a `UiProxy` without ever touching `Ui`; the UI thread drains commands on its event loop, cancels jobs cooperatively, and joins workers on window close. Headless twin: `mock_background_tasks`.
- `gui_taborder` — Focus traversal over a small form: creation-order tab order that skips disabled widgets, non-focusable kinds, and `set_focusable(false)` overrides, with a live status line and focus-event log. Headless twin: `mock_taborder`.
- `gui_keyboard` — Keyboard/IME event stream: focus the message field and watch `KeyDown` → `Char` → `KeyUp` ordering, `CompositionChanged` preedits, commits, and contract guards in the log and counters. Headless twin: `mock_keyboard`.
- `gui_access` — Accessibility inspector: every control carries an accessible name/description through the shared API, and the readout shows role, announced name, projected state, and action vocabulary — the Delete row flips live as the disable toggle drives `set_enabled`. Headless twin: `mock_access`.
- `gui_artprov` — Stock art provider: role icons resolved per DPI variant (small/large at 2x) and theme mode (light/dark), Light/Dark buttons that re-resolve every preview, and ten native-tier probes that show real system icons (Win32 `SHGetStockIconInfo` shell art plus the legacy `IDI_QUESTION` resource, GTK icon theme with symbolic fallbacks, Cocoa SF Symbols with `NSImageName*` fallbacks) or the typed `UnsupportedCapability` message. Headless twin: `mock_artprov`.

### Running Examples

Run examples with the feature for your platform:

```bash
# Windows
cargo run --features windows-backend --example gui_todo_board
cargo run --features windows-backend --example gui_controls_lab

# Linux (GTK4)
cargo run --features gtk-backend --example gui_todo_board
cargo run --features gtk-backend --example gui_controls_lab

# macOS (Cocoa)
cargo run --features cocoa-backend --example gui_todo_board
cargo run --features cocoa-backend --example gui_controls_lab
```

Run all native widget examples sequentially:
- Linux / macOS: `./scripts/run_widget_examples.sh`
- Windows PowerShell: `powershell -ExecutionPolicy Bypass -File .\scripts\run_windows_widget_examples.ps1`
- Windows CMD: `scripts\run_windows_widget_examples.bat`

---

## Running Tests & Headless Verification

### Portable Unit & Mock Tests

```bash
cargo test
```

### Headless Widget Matrix

```bash
cargo nextest run --profile ci
```

This runs the Mock-backend unit and functional tests covering every widget kind (see `docs/quality/testing-matrix.md`).

### Automated Screenshots for Docs

Generate screenshots for every native `gui_widget_*` example and save them under `docs/screenshots/widgets`:

```bash
./scripts/capture_gui_widget_screenshots.sh
```

The Web and TUI lanes write to their own roots and are serialized with desktop capture scripts; see the [TUI and Web screenshot capture contract](docs/design/tui-and-wasm-screenshot-contract.md):

```bash
./scripts/capture_web_screenshots.sh   # docs/screenshots/web/{apps,demos,widgets}
./scripts/capture_tui_screenshots.sh   # docs/screenshots/tui/{apps,demos,widgets}
```

### Example Matrix

| Example | Purpose | Backends |
|---|---|---|
| `gui_multi_widget` | Generic multi-widget baseline | GTK, Win32, Cocoa |
| `gui_spin_control` | Spin checkbox + speed selector pattern | GTK, Win32, Cocoa |
| `gui_widget_vulkan_canvas` | Vulkan host canvas and renderer integration | GTK, Win32 (`vulkan-demo` for animated cube) |
| `gui_widget_metal_canvas` | Apple Metal host canvas and cube renderer integration | Cocoa (+ Mock twin) |
| `gui_gpu_paint` | Interactive hardware-accelerated 3D GPU viewport (Metal on macOS, Vulkan on Win32/GTK) | Cocoa, GTK, Win32 |
| `native-gui-builder` (`-p native-gui-builder`) | Visual GUI builder with live preview, generated Rust UI code, and JSON save/load | GTK, Win32, Cocoa |
| `gui_todo_board` | Kanban TODO app template (shared core, persistence, menus) | GTK, Win32, Cocoa (+ Mock twin) |
| `gui_file_manager` | Cross-platform file manager (shared core, native menus, OS trash) | GTK, Win32, Cocoa (+ Mock twin) |
| `gui_markdown_editor` | Live-rendered Markdown editor (RichText, styles, image paste, drag & drop) | GTK, Win32, Cocoa (+ Mock twin) |
| `gui_text_editor` | Minimal text editor app template (shared core, menus, open/save) | GTK, Win32, Cocoa (+ Mock twin) |
| `gui_wysiwyg_editor` | WYSIWYG designer shell (Canvas placement/selection, widget tree, inspector, JSON design docs) | GTK, Win32, Cocoa (+ Mock twin) |
| `gui_example_browser` | Branded launcher: browse, read about, preview, and launch every example | GTK, Win32, Cocoa (+ Mock twin) |
| `gui_controls_lab` | Controls lab (searchable catalog, live preview, inspector, event log) | GTK, Win32, Cocoa (+ Mock twin) |
| `gui_preferences` | Preferences dialog (tabbed settings, collapsible advanced, validation, persistence) | GTK, Win32, Cocoa (+ Mock twin) |
| `gui_wizard` | Setup wizard: per-page validation, blocked navigation, conditional routing, review/commit with masked summary (composition only) | GTK, Win32, Cocoa (+ Mock twin) |
| `gui_calendar_planner` | DatePicker-driven appointments with validated editing and persistence | GTK, Win32, Cocoa (+ Mock twin) |
| `gui_spreadsheet` | Editable sheet: inline text/number/checkbox editors, commit/cancel, header and totals formatting, computed totals | GTK, Win32, Cocoa (+ Mock twin) |
| `gui_folder_watcher` | Debounced folder-change stream into a live log via `UiProxy` (pause/resume, coalescing, stale rejection) | GTK, Win32, Cocoa (+ Mock twin) |
| `gui_download_manager` | HTTP downloads through `UiProxy`: byte/percent progress, cancel/retry with partial-file cleanup, persisted completed list (std-only demo server) | GTK, Win32, Cocoa (+ Mock twin) |
| `gui_socket_chat` | Event-driven TCP chat via `UiProxy` against an in-process echo server: status, Disconnect/Reconnect, transcript surviving reconnects | GTK, Win32, Cocoa (+ Mock twin) |
| `gui_drawing_board` | Raster drawing editor: tools, brush size, palette, retained canvas surface, undo/redo, Save/Save As, close guard | GTK, Win32, Cocoa (+ Mock twin) |
| `gui_photo_gallery` | Photo lighttable: paged thumbnails, filters/search/sorts, ratings/favorites, viewer, slideshow, inspector | GTK, Win32, Cocoa (+ Mock twin) |
| `gui_background_tasks` | Worker threads post progress through `UiProxy` (non-blocking, cancellable) | GTK, Win32, Cocoa (+ Mock twin) |
| `gui_taborder` | Focus traversal: creation order, disabled/non-focusable skipping, overrides, wrap-around | GTK, Win32, Cocoa (+ Mock twin) |
| `gui_keyboard` | Keyboard/IME event stream: `KeyDown` → `Char` → `KeyUp`, preedits, commits, guards | GTK, Win32, Cocoa (+ Mock twin) |
| `gui_access` | Accessibility inspector: names/roles/state over real controls, live state flips | GTK, Win32, Cocoa (+ Mock twin) |
| `gui_artprov` | Stock art provider: role icons per DPI variant and theme mode, native system-icon tier with typed capability gaps | GTK, Win32, Cocoa (+ Mock twin) |
| `gui_event_dispatch` | Event polling and dispatch flow | GTK, Win32, Cocoa |
| `gui_menu_example` | Native menu and menu-item callbacks | GTK, Win32, Cocoa |
| `gui_widget_data_list` | Data list population/updates | GTK, Win32, Cocoa |
| `gui_widget_data_grid` | Interactive task table with filtering, sorting, selection, and activation | GTK, Win32, Cocoa (+ Mock twin) |
| `gui_widget_toolbar` | Tool strip: art-provider icons with icon/text display modes, separators, radio group, dropdown and disabled tools, programmatic state, hover and right-click events | Win32, GTK, Cocoa (+ Mock twin) |
| `gui_widget_theme` | Theme tokens applied natively: dark/light switch, typography, per-widget overrides | GTK, Win32, Cocoa |

---

## CI Coverage

CI runs a platform/backend matrix on GitHub Actions (see [`.github/workflows/ci.yml`](.github/workflows/ci.yml)):

| Cell | OS | Backend | Levels |
|---|---|---|---|
| `mock-ubuntu` / `mock-windows` / `mock-macos` | hosted runners | Mock | L0–L2 |
| `gtk-ubuntu` | Ubuntu | GTK4 (X11, headless) | L0–L4 |
| `win32-windows` | Windows | Win32 | L0–L3 |
| `cocoa-macos` | macOS | Cocoa | L0–L2 |

- Tests run with `cargo nextest`; JUnit XML is published as per-cell check annotations on pull requests.
- The GTK cell compiles and runs the GTK backend, runs every `gui_*` example headlessly, captures one screenshot per widget, and validates the screenshot manifest.
- Additional gates: `cargo fmt --check`, `cargo clippy` (per backend feature), doctests, coverage, and an MSRV check (Rust 1.92, the workspace `rust-version`).
- Full details and the per-widget screenshot gallery: [`docs/quality/testing-matrix.md`](docs/quality/testing-matrix.md).

### Local Checks Before a Pull Request

See [Contributing](#contributing) for where to start. Before opening a pull request, run the same checks locally:

```bash
cargo nextest run --profile ci
cargo check --examples
cargo fmt --all -- --check
cargo clippy --all-targets
```

On Windows, also run:
```bash
cargo check --examples --features windows-backend
cargo nextest run --profile ci --no-default-features --features windows-backend
powershell -ExecutionPolicy Bypass -File .\scripts\run_windows_widget_examples.ps1
```

Linux (GTK backend), when GTK4 dev libs are available:
```bash
cargo check --examples --features gtk-backend
bash scripts/run_widget_examples_headless.sh
```

On macOS, also run:
```bash
cargo check --examples --features cocoa-backend
cargo test --features cocoa-backend --lib
```

---

## Contributing

`native-gui` is built in the open, and contributions are welcome. Good first steps:

Start here:
- `CONTRIBUTING.md` for workflow and validation checks.
- `docs/reference/widget-reference.md` for the shared widget API.
- `docs/guides/custom-widget-authoring-recipe.md` for composing custom controls from existing primitives.
- `.github/ISSUE_TEMPLATE/feature-epic.yml` and `.github/ISSUE_TEMPLATE/backend-parity.yml` for structured issue intake.

Ways to contribute:
- ➕ **Add a shared widget** — follow the doc-first workflow in `CONTRIBUTING.md`; every new widget ships with GTK, Win32, Cocoa, and Mock implementations, a `gui_*` example, and Mock unit/functional tests.
- 🧪 **Expand test coverage** — functional tests for the headless `Mock` backend run in CI and are a low-friction, high-impact way to contribute.
- 📚 **Improve docs & examples** — polish the tutorial, expand the widget reference, and grow the screenshot gallery.
- 🐛 **Report & fix issues** — cross-platform regressions are the most valuable fixes.

We follow the **doc-first** workflow: specify the widget against the shared API, then implement it on each backend with examples and tests. Read `docs/quality/test-plan.md` and `docs/guides/tutorial.md` to get up to speed.

### Sponsorships & Funding

This project is **MIT licensed**. You do not need a service subscription or donation to use it commercially.

**Support the open-source work.** Voluntary tips and sponsorships help sustain maintenance, tests, documentation, and backend work. [Contact Chris via GitHub Issues](https://github.com/chrisliebert/native-gui-rs/issues) or sponsor on GitHub. Donations do not buy support commitments or priority fixes.

### Native GUI Assurance: Commercial Engineering Help

**Open-source freedom. A commercial engineering partnership.**

Need help evaluating Native GUI, preparing a release, investigating an integration issue, or funding a capability your application needs? **Chris Liebert** provides **Native GUI Assurance** around four scoped offers:

- **Readiness Review:** assess platform fit, essential workflows, and adoption risks.
- **Team:** agreed issue triage and engineering guidance.
- **Release:** scoped validation, migration review, and maintenance assessment.
- **Sponsored Engineering:** separately quoted work with milestones and acceptance evidence.

[Discuss your project on GitHub Issues](https://github.com/chrisliebert/native-gui-rs/issues) to discuss your application, target platforms, and timeline. Pricing is quote-based; availability, coverage, and any response commitments require agreement. No blanket parity, certification, guaranteed fixes, or 24/7 coverage is implied.

**You pay for assistance, not permission:** the MIT core remains available for commercial use whether or not you buy Assurance.

### AI-Augmented Development

Native GUI was conceived, architected, and engineered by Chris Liebert. To tackle the massive surface area required for true native desktop fidelity across Windows, Linux, and macOS (plus Web and TUI targets), the project actively leverages modern AI-augmented workflows and autonomous agent pipelines as engineering force multipliers.

AI tooling is employed to accelerate mechanical and repetitive tasks—such as expanding test fixture variations, tracking multi-platform screenshot baselines, running adversarial review simulations, and keeping documentation synchronized with code. Every architectural invariant, low-level FFI binding, safety boundary, and design decision remains strictly human-led and verified, ensuring authentic platform craftsmanship and rock-solid reliability.

---

## License

MIT © `native-gui` contributors.

### Contributors

- [Chris Liebert](https://github.com/chrisliebert)

Other contributions are welcome! Contributions of all kinds—bug fixes, new widgets, tests, and documentation—are warmly welcomed. Please see [CONTRIBUTING.md](CONTRIBUTING.md) to get started.

---

## Additional Docs

- [Changelog](CHANGELOG.md)
- [Tutorial](docs/guides/tutorial.md)
- [Embedding Guide](docs/guides/embedding-native-gui.md)
- [Vulkan Surface Integration Guide](docs/guides/vulkan-surface.md)
- [High-DPI Guide](docs/guides/high-dpi.md)
- [User Stories](docs/prds/user-stories.md)
- [Test Plan](docs/quality/test-plan.md)
- [Widget Reference](docs/reference/widget-reference.md)
- [Screenshot Gallery](docs/screenshot-gallery.md)
- [Examples Index](docs/examples-index.md)
- [Release Checklist](docs/quality/release-checklist.md)
