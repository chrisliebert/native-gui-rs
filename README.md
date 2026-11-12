# Native GUI

<img align="right" src="docs/screenshots/brand/mark.svg" width="96" alt="Native GUI mark">

[![CI](https://github.com/chrisliebert/native-gui-rs/actions/workflows/ci.yml/badge.svg)](https://github.com/chrisliebert/native-gui-rs/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![Source: GitHub](https://img.shields.io/badge/source-GitHub-blue.svg)](https://github.com/chrisliebert/native-gui-rs)

**Write once. Ship native. Test anywhere.**

If you are building a desktop app in Rust, you should not have to choose between a webview shell and a custom-drawn imitation of the operating system. `native-gui` gives you a shared widget model while leaving rendering and interaction to the genuine native backend.

<p align="center">
  <a href="docs/screenshots/comparisons/showcase_hero.png">
    <img src="docs/screenshots/comparisons/showcase_hero.png" alt="Native GUI — One Rust Codebase across Windows 11 Win32, macOS Cocoa, and Linux GTK4" width="100%">
  </a>
  <br>
  <em>The exact same Rust application (<a href="apps/native-gui-examples/examples/gui_todo_board.rs"><code>gui_todo_board.rs</code></a>) running natively with genuine Windows 11 (Win32), macOS Sequoia (Cocoa / AppKit), and Linux (GTK4) controls.</em>
</p>

### What is Native GUI? (in 10 seconds)

- ⚡ **Zero-IPC, direct-FFI native controls:** No webview shell, no embedded browser runtime, and no asynchronous IPC serialization bridge. Your application invokes native platform controls (`user32.dll` on Windows, GTK4 on Linux, AppKit on macOS via modern `objc2`) directly via in-process FFI, delivering sub-millisecond responsiveness, authentic OS look-and-feel, and a fraction of the memory footprint of webview shells (~16 MB RSS vs 150+ MB).
- 🎨 **100% genuine OS fidelity:** Win32, GTK4, and Cocoa own control rendering, system font rasterization (Segoe UI, SF Pro, Cantarell), keyboard navigation, IME composition, system menus, native dialogs, and platform accessibility (MSAA/UI Automation, NSAccessibility, AT-SPI2). Not an imitation canvas engine.
- 🧪 **Deterministic headless UI testing in CI:** The built-in `Mock` backend provides a complete, zero-GUI widget graph for deterministic UI testing in CI without a display server, virtual framebuffer (`Xvfb`), or GPU drivers. Test full application workflows, widget hierarchies, layouts, and state transitions in standard `cargo test` runs executing in milliseconds.
- 🚀 **Compact binary & lean footprint:** Single-window apps compile to **~0.9 MB** stripped release binary (tools/size-probe 2026-10-03 baseline; conservative 0.90 MB Linux GTK4 release-small), fitting comfortably in lightweight systems utilities or background tools.
- 🪟 **Native GPU boundary:** `VulkanCanvas` provides a host surface for Vulkan rendering beside ordinary controls on supported Win32 and GTK4 lanes; `MetalCanvas` provides a native Apple Metal (`CAMetalLayer`) surface on macOS; CAP-026 capability discovery and degradation APIs are implemented (B-719).
- 📜 **MIT Licensed:** Free forever. No dual-licensing or commercial restrictions.

---

### Supported Backends

It provides one shared desktop widget API backed by each platform's native controls:

- 🪟 **Windows** — real Win32 controls via `windows-rs` (`user32.dll` / `comctl32.dll`)
- 🍎 **macOS** — real Cocoa / AppKit controls via modern `objc2` with Apple Silicon support, Metal graphics surface, and native window chrome (see [macOS platform docs](docs/platforms/macos.md))
- 🐧 **Linux** — real GTK4 controls via `gtk4-rs` with Vulkan surface support (Wayland and X11)
- 🧪 **Mock** — a headless, zero-GUI backend for deterministic tests and CI without a display server
- 🌐 **Web** — WebAssembly / HTML5 DOM backend (`native-gui-web`)
- 🖥️ **TUI** — headless cell-grid terminal backend (`native-gui-tui`)

📸 **See it running:** the [Screenshot Gallery](docs/screenshot-gallery.md) is the visual comparison gallery covering every application, demonstration, and widget across the Windows, Linux, macOS, Web, and TUI lanes.

## Visual Application Showcase

See how the same backend-agnostic Rust code translates into authentic platform controls across Windows, macOS, and Linux:

<details open>
<summary><b>🎛️ Controls Lab: 30+ Native Controls Side-by-Side</b> (click to expand/collapse)</summary>

<p align="center">
  <a href="docs/screenshots/comparisons/showcase_controls_lab.png">
    <img src="docs/screenshots/comparisons/showcase_controls_lab.png" alt="Native Controls Lab on Windows Win32, macOS Cocoa, and Linux GTK4" width="100%">
  </a>
  <br>
  <em>Every core widget — buttons, checkboxes, radio buttons, sliders, spinboxes, progress bars, text fields, tabs, split panes, and tree views — rendered with native OS toolkits. Source: <a href="apps/native-gui-examples/examples/gui_controls_lab.rs"><code>gui_controls_lab.rs</code></a> (headless twin: <a href="apps/native-gui-examples/examples/mock_controls_lab.rs"><code>mock_controls_lab.rs</code></a>).</em>
</p>

</details>

<details>
<summary><b>📊 CSV Workbench: Production-Grade Tabular Data</b> (click to expand/collapse)</summary>

<p align="center">
  <a href="docs/screenshots/comparisons/showcase_csv_editor.png">
    <img src="docs/screenshots/comparisons/showcase_csv_editor.png" alt="CSV Workbench on Windows Win32, macOS Cocoa, and Linux GTK4" width="100%">
  </a>
  <br>
  <em>Production desktop complexity: live tabular data grids, inline editors, formula calculation, menus, file dialogs, and native dark theming. Source: <a href="apps/native-gui-examples/examples/gui_csv_editor.rs"><code>gui_csv_editor.rs</code></a> (headless twin: <a href="apps/native-gui-examples/examples/mock_csv_editor.rs"><code>mock_csv_editor.rs</code></a>).</em>
</p>

</details>

<p align="center">
  👉 <strong>Explore all 75+ runnable examples and widgets in the <a href="docs/screenshot-gallery.md">Screenshot Gallery</a></strong> (Windows, macOS, Linux, Web, and TUI).
</p>

## Quick Code Preview

Build a native desktop application in just a few lines of clean, idiomatic Rust:

```rust
use native_gui::{Ui, WidgetKind, UiEvent};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // 1. Initialize the native backend for the active operating system
    let backend = native_gui::default_backend("My Native App")?;
    let mut ui = Ui::new(backend);

    // 2. Create native controls (Window, Container, Button)
    let window = ui.create(WidgetKind::Window, Some("Hello Native GUI"))?;
    let container = ui.create(WidgetKind::Container, None)?;
    let button = ui.create(WidgetKind::Button, Some("Click Me!"))?;

    // 3. Assemble hierarchy and show
    ui.attach(window, container)?;
    ui.attach(container, button)?;
    ui.set_container_padding(container, 16)?;
    ui.show(window)?;

    // 4. Native event loop with typed events
    ui.run_until_closed(|event| {
        if let UiEvent::Clicked { widget_id } = event {
            if widget_id == button {
                println!("Native button clicked!");
            }
        }
    })?;
    Ok(())
}
```

### Deterministic Headless Testing (No Display Server Needed!)

Test complete UI flows, button clicks, and state transitions headlessly in CI with millisecond runtimes:

```rust
#[test]
fn test_ui_flow_headlessly() {
    use native_gui::{Ui, WidgetKind, UiEvent};
    use native_gui::backend::mock::MockBackend;

    // Use MockBackend — zero display server, zero GPU, runs anywhere!
    let mut ui = Ui::new(MockBackend::new());
    let btn = ui.create(WidgetKind::Button, Some("Submit")).unwrap();

    // Verify initial state
    assert_eq!(ui.widget_text(btn).unwrap(), "Submit");

    // Simulate native click and assert state
    ui.dispatch_synthetic_event(UiEvent::Clicked { widget_id: btn });
}
```

Want to explore before writing code? Start the [Example Browser](docs/README.md#try-native-gui-before-building-run-the-example-browser)
from the repository root to browse and launch the examples. For your first app,
follow the [tutorial](docs/guides/tutorial.md). Use the
[testing matrix](docs/quality/testing-matrix.md) and
[claim-to-evidence ledger](docs/quality/claim-evidence-ledger.md) to distinguish
implemented APIs, native runtime evidence, and remaining capability gaps.

**Building a production desktop app?** Explore
[Native GUI Assurance](docs/business/native-gui-assurance.md): scoped engineering help,
release guidance, and sponsored development with **Chris Liebert**.
[Discuss your project](https://github.com/chrisliebert/native-gui-rs/issues).
Engagements are subject to scope and capacity; the public core stays MIT.

**Project announcement:** [Read the Native GUI press release](docs/business/press-release.md).
For voluntary project support, see the [donation and sponsorship status](docs/business/donations-and-sponsorship.md).
No public donation checkout is verified or active yet.

```bash
cargo add native-gui --git https://github.com/chrisliebert/native-gui-rs
```

`native-gui` is the canonical package name, but it is
not yet published on crates.io. Install from GitHub as shown above; Cargo.lock
records the resolved Git revision for reproducible builds. Enable the matching
native backend feature when you are ready to open a window.

Defaults select `full`, including Mock and the optional core modules. For a lean
consumer, use `--no-default-features` and select a backend explicitly (`mock`,
`gtk`, `win32`, or `cocoa`) plus only the modules you use, such as `routes` or
`bindings`. Serde support, including JSON window-state persistence, is opt-in
through the `serde` feature (`--features serde`); it is not part of the default
dependency graph. No native backend is enabled by default.

## What you get

- **Deterministic headless Mock backend:** Built-in headless backend enabling 100% deterministic UI testing in CI without a display server. Test widgets, layouts, menus, and event flows with zero display dependencies.
- Shared widget model (33 kinds: `Window`, `Container`, `Label`, `Button`, `RadioButton`, `Slider`, `SpinBox`, `Separator`, `GroupBox`, `Tabs`, `Image`, `DatePicker`, `LinkLabel`, `ListView`, `TreeView`, `SplitPane`, `FileChooserDialog`, `AlertDialog`, `TextInput`, `TextArea`, `VulkanCanvas`, `MetalCanvas`, `Checkbox`, `ComboBox`, `ProgressBar`, `DataList`, `DataGrid`, `Canvas`, `ColorDialog`, `FontDialog`, `Toolbar`, `Calendar`, `RichText`)
- Shared event model (`UiEvent`) with polling and dispatch
- Window callbacks (`on_window_close`, `on_window_resize`)
- Native menu APIs with selection callbacks
- Container direction control (`Vertical` / `Horizontal`)
- Container scroll control (`set_container_scroll` for vertical/horizontal scroll)
- Dialog widget APIs (`FileChooserDialog`, `AlertDialog`, `set_alert_level`)
- Portable colour picker (`ColorDialog`): shared RGBA model, `ColorDialogData` preferences, live `ColorChanged` preview and `ColorSelected` accept/cancel events, deterministic Mock injection; native on Cocoa (`NSColorPanel`) with unified multi-backend data structures
- Portable font picker (`FontDialog`): shared `FontDescriptor`/`FontEffects` model, clamped size ranges, live `FontChanged` preview, `FontSelected` accept/cancel and `HelpRequested` events, deterministic Mock injection; native on Cocoa (`NSFontPanel`)
- Portable toolbar (`Toolbar`): stable `ToolId`s that survive rebuilds, separators, art-provider tool icons via `IconRole` (`IconAndText`/`IconOnly`/`TextOnly` display modes), checkable and exclusive radio tools, `ToolUpdate` patches, silent programmatic `set_tool_state`, and `ToolActivated`/`ToolToggled`/`ToolDropdown`/`ToolHovered`/`ToolContext` events with deterministic Mock injection — native Win32 and GTK4 compositions
- Button art: `Ui::set_icon(widget_id, Some(IconRole))` renders a stock-art role beside a `Button` or `FileChooserDialog` label on supported backends (GTK child composition, Win32 `Button_SetImageList`, Cocoa `NSButton.image`)
- Data widget content APIs (`set_data_list_items`, `set_data_grid_rows`)
- Clipboard APIs for data widgets (`copy_to_clipboard`, `paste_from_clipboard`)

### Deterministic headless UI testing (Mock backend)

- Test complete UI workflows headlessly in CI without a display server (no Xvfb, Wayland compositor, or virtual screen required).
- The `MockBackend` records widget creation, property mutations, layout allocations, and event dispatches entirely in memory.
- Drive user interactions programmatically (`ui.dispatch_events(...)`, synthetic events, background tasks) and assert widget state synchronously in pure Rust unit tests.
- Instant test runs on every operating system — Windows, Linux, and macOS — ensuring reliable, non-flaky test passes in standard CI pipelines.

### Dialog and picker widgets

Native GUI delegates file picking, alerts, color selection, and font choices to genuine platform dialogs:

| Widget | Native OS Implementation | Creation & Configuration | Supported Events |
|---|---|---|---|
| **`FileChooserDialog`** | Win32 `IFileDialog`<br>GTK4 `GtkFileChooserNative`<br>Cocoa `NSOpenPanel` | `ui.create(WidgetKind::FileChooserDialog, Some("Choose file…"))`<br>`ui.set_text(...)` to change button label | `UiEvent::SelectionChanged { selected, index }` |
| **`AlertDialog`** | Win32 `MessageBoxW`<br>GTK4 `GtkAlertDialog`<br>Cocoa `NSAlert` | `ui.create(WidgetKind::AlertDialog, Some("Message"))`<br>`ui.set_alert_level(..., AlertLevel::{Info\|Warning\|Error})` | Native system dialog with severity icon |
| **`ColorDialog`** | Cocoa `NSColorPanel`<br>GTK / Win32 shared data | `ui.create(WidgetKind::ColorDialog, Some("Pick colour…"))`<br>`ui.set_color_dialog_data(..., ColorDialogData { .. })` | `UiEvent::ColorChanged { color }`<br>`UiEvent::ColorSelected { color }` |
| **`FontDialog`** | Cocoa `NSFontPanel`<br>GTK / Win32 shared data | `ui.create(WidgetKind::FontDialog, Some("Pick font…"))`<br>`ui.set_font_dialog_data(..., FontDialogData { .. })` | `UiEvent::FontChanged { descriptor }`<br>`UiEvent::FontSelected`<br>`UiEvent::HelpRequested` |

### Toolbars (`Toolbar`)

Portable toolbar strip with art-provider tool icons, toggle/radio states, dropdowns, and native integration (Win32 `TOOLBARCLASSNAME`, GTK4 `Box`):

```rust
let toolbar = ui.create(WidgetKind::Toolbar, Some("Main"))?;
ui.set_toolbar_items(toolbar, vec![
    ToolbarItem::Tool(ToolSpec::new(1, "New").with_icon(IconRole::DocumentNew)),
    ToolbarItem::Tool(ToolSpec::new(2, "Open").with_icon(IconRole::FolderOpen)),
    ToolbarItem::Separator,
    ToolbarItem::Tool(ToolSpec::new(3, "Cut").with_icon(IconRole::EditCut)),
])?;
```

- **Events:** `ToolActivated`, `ToolToggled`, `ToolDropdown`, `ToolHovered`, `ToolContext`.
- **Features:** Stable `ToolId`s, art-provider icons (`IconRole`), checkable and exclusive radio groups, dynamic `update_tool` patches, and silent programmatic `set_tool_state`.

### Text input choices

- Use `TextInput` for single-line values (short fields and compact forms).
- Use `TextArea` for multiline editing with word wrap (notes, descriptions, and longer text).
- Use `RichText` for styled documents with inline formatting runs (`TextRun`), links, and in-flow images.
- All are updated with `Ui::set_text(...)` and emit `UiEvent::TextChanged`.

### Vulkan canvas

- Use `VulkanCanvas` as a native drawable host area for Vulkan rendering on supported Win32 and GTK4 lanes.
- Typical setup: create `VulkanCanvas`, size it with `Ui::set_size(...)`, then attach it to a container/window.
- Retrieve backend-native host handle info with `Ui::vulkan_canvas_handle(widget_id)`.
- See `apps/native-gui-examples/examples/gui_widget_vulkan_canvas.rs` for embedded Vulkan cube-renderer code.
- Enable the example renderer code with feature flag `vulkan-demo`.
- Cocoa has no Vulkan surface: creating a `VulkanCanvas` returns `GuiError::UnsupportedCapability("vulkan_surface")`. Query `Ui::gpu_surface_capabilities()` and choose a `GpuDegradationPolicy` as described by [CAP-026](docs/decisions/cap-026-gpu-surface-contract.md), or use `MetalCanvas` on macOS.

#### ash surface wiring sketch

```rust
use ash::vk;
use native_gui::VulkanCanvasHandle;

let handle = ui.vulkan_canvas_handle(canvas_id)?;

match handle {
  VulkanCanvasHandle::Win32 { hwnd, hinstance } => {
    let create_info = vk::Win32SurfaceCreateInfoKHR::default()
      .hwnd(hwnd as vk::HWND)
      .hinstance(hinstance as vk::HINSTANCE);
    let _ = create_info;
  }
  VulkanCanvasHandle::Wayland { surface, display } => {
    let create_info = vk::WaylandSurfaceCreateInfoKHR::default()
      .surface(surface as *mut vk::wl_surface)
      .display(display as *mut vk::wl_display);
    let _ = create_info;
  }
  VulkanCanvasHandle::X11 { window, display } => {
    let create_info = vk::XlibSurfaceCreateInfoKHR::default()
      .window(window as vk::Window)
      .dpy(display as *mut vk::Display);
    let _ = create_info;
  }
  VulkanCanvasHandle::Mock { .. } => {
    // No native Vulkan surface on the mock backend.
  }
}
```

Notes:
- Win32 and Linux (Wayland/X11) are returned explicitly via `VulkanCanvasHandle` variants.
- The Vulkan demo example (`gui_widget_vulkan_canvas`) now sets up instance/surface/device/swapchain/pipeline and renders an animated cube when `vulkan-demo` is enabled.

### Metal canvas (macOS)

- Use `MetalCanvas` as a native drawable host area for Apple Metal rendering on macOS (`cocoa` backend).
- Retrieve native Metal handles with `Ui::metal_canvas_handle(widget_id)` returning `MetalCanvasHandle { ns_view, ca_metal_layer, mtl_device }`.
- See `apps/native-gui-examples/examples/gui_widget_metal_canvas.rs` and `apps/native-gui-examples/examples/gui_gpu_paint.rs` for real-time 3D Metal cube rendering.

### Menu shortcut formats

Use `Ui::add_menu_item_with_shortcut(menu_id, "Label", Some("Shortcut"))`.

Supported patterns:

- `Ctrl+Q`
- `Ctrl+Shift+S`
- `Alt+F4`
- `F5`

Supported modifiers: `Ctrl`, `Shift`, `Alt`.
Supported keys: letters/numbers, function keys (`F1`..`F24`), and named keys (`Enter`, `Escape`, `Tab`, `Space`, `Delete`).

## Quick start

*(Note: `native-gui`; `native-gui` is the canonical package)*

### 1) Validate your environment

Install the [platform-specific developer prerequisites](CONTRIBUTING.md#developer-environment-setup)
before native builds or screenshot reviews: GTK4 headers plus Xvfb, xdotool, and
ImageMagick on Linux; MSVC Build Tools and the Windows SDK on Windows; Xcode
Command Line Tools on macOS. Mock tests do not need GUI or capture tools.

```bash
cargo test
```

### 2) Run the headless test matrix

```bash
cargo nextest run --profile ci   # or: cargo test
```

### 3) Run native GUI examples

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

### 4) Use the visual GUI builder tool

You can run the WYSIWYG builder directly from the repo, or install it globally to use anywhere.

Install globally (macOS):
```bash
cargo install --path . --bin gui_builder_app --features cocoa-backend
```

Install globally (Linux):
```bash
cargo install --path . --bin gui_builder_app --features gtk-backend
```

Install globally (Windows):
```bash
cargo install --path . --bin gui_builder_app --features windows-backend
```

Run from source:
```bash
cargo run --features <cocoa-backend|gtk-backend|windows-backend> --bin gui_builder_app
```

The designer's **File > Export Rust source** and **Export runnable project**
actions validate the current design, preview destination files and capability
diagnostics, and refuse collisions. Generated projects use an explicit local
checkout dependency, build/run on Mock by default, and never execute commands
as part of export. See the [designer export guide](docs/guides/designer-export.md)
for native backend selection and fields that cannot yet be projected.

### 5) Follow the tutorial

- [Tutorial](docs/guides/tutorial.md)

## Architecture

`native-gui` keeps the entire widget model backend-agnostic: applications build a widget graph through `Ui<B: Backend>`, each backend translates that graph into genuine platform controls, and native events are normalized back into `UiEvent`.

### Layered architecture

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
        COCOAB["macos_cocoa - macOS + cocoa-backend (Shipped)"]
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
  - `backend::macos_cocoa::MacosBackend` (macOS + `cocoa-backend` feature; shipped with modern `objc2`)
- `backend::mock::MockBackend` is used for tests and no-GUI examples.

### Backends are selected at compile time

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
    LIB --> MAC["macos_cocoa - macOS + cocoa-backend, AppKit controls (Shipped)"]
    MOCK --> TESTS["cargo test / cargo nextest run --profile ci"]
```

### Event lifecycle

Native callbacks are normalized into `UiEvent`s by the backend, then drained by
`Ui::dispatch_events` (non-blocking) or `Ui::run_until_closed` (blocking until
`WindowClosed`). Before invoking your handler, dispatch updates focus state,
recomputes registered layout roots on resize, and runs registered callbacks.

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

### Recommended app structure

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

## How Native GUI compares

| Dimension | **native-gui** | iced | egui | Slint | Tauri |
|---|:---:|:---:|:---:|:---:|:---:|
| **Rendering** | **Native OS widgets**<br>(Win32 / GTK4 / Cocoa) | Software (GPU) | Immediate-mode (GPU) | Native *or* software | **Webview**<br>(web UI) |
| **Architecture & IPC** | **Zero-IPC, direct FFI**<br>(in-process controls) | Direct GPU | Direct GPU | Direct FFI / GPU | **Async IPC bridge**<br>(JSON over IPC) |
| **Cross-platform** | Windows, Linux, macOS (Shipped) | ✅ | ✅ | ✅ | ✅ |
| **Control appearance** | **Platform controls**<br>(Win32, GTK4, AppKit) | ≈ themed | ≈ themed | ✅ with native renderer | ❌ web styling |
| **Headless CI test backend** | ✅ built-in `Mock`<br>(no display server) | ⚠ via test harness | ✅ via egui | ⚠ | ❌ needs browser |
| **Embedded GPU canvas** | Partial: `VulkanCanvas`<br>CAP-026 degradation (B-719) | ✅ | ✅ | ✅ | ✅ (web) |
| **Binary Footprint** | **~0.9 MB** stripped release binary<br>(tools/size-probe 2026-10-03 baseline; conservative 0.90 MB Linux GTK4 release-small) | Small | Small | Small | Ships a webview<br>(~150+ MB RSS) |

### Key differentiators

- **Zero-IPC, direct-FFI native control advantage:** Unlike webview wrappers (such as Tauri or Electron) that run application logic in one process and serialize state over an asynchronous IPC bridge to a multi-process browser engine, `native-gui` invokes platform controls directly via in-process FFI (`windows-rs`, `gtk4-rs`, `objc2`). There is zero IPC serialization overhead, zero DOM reconciliation latency, and no background browser process consuming hundreds of megabytes of RAM.
- **Authentic native controls:** Your buttons, text inputs, file dialogs, menus, and scrollbars are genuine OS controls rendered and managed by the operating system, with automatic platform keyboard shortcuts, IME text input, high-DPI scaling, and native accessibility (MSAA/UI Automation on Windows, AT-SPI2 on Linux, NSAccessibility on macOS).
- **Deterministic headless CI testing:** Unlike browser-based frameworks that require heavy headless browser binaries, WebDriver harnesses, or virtual X11 servers (`Xvfb`), `native-gui` applications can run their entire UI suite headlessly via the built-in `MockBackend` in pure Rust `cargo test` runs on standard CI runners in milliseconds.

### Lean & embeddable

Embedding a GUI into a systems tool, CLI utility, or background daemon should not require bundling a 150 MB browser runtime. `native-gui` binds directly to system libraries (`user32.dll`, GTK4, AppKit) via direct FFI:

- **Compact binary footprint:** Single-window binaries compile to **~0.9 MB** (tools/size-probe 2026-10-03 baseline; Linux GTK4 release-small 0.90 MB) with size-optimized release profiles (`opt-level = "s"`, LTO, abort, strip), fitting comfortably inside the `< 2.0 MB` CI budget.
- **Low runtime overhead:** Operates at **~16 MB RSS** without a multi-process browser engine or heavyweight canvas backing store.
- **Zero-display headless tests:** `MockBackend` compiles without native GUI libraries, enabling fast deterministic tests in `[dev-dependencies]` with `default-features = false, features = ["mock"]`.

See the complete [Embedding Guide](docs/guides/embedding-native-gui.md) for target-specific `Cargo.toml` examples, recommended release profiles, and feature cost breakdowns.

**The one-liner:** `native-gui` is a shared Rust API for native desktop controls with a headless test backend.

## Visual gallery and examples

- **[Screenshot Gallery](docs/screenshot-gallery.md)** — The visual comparison gallery: every application, demonstration, and widget, showing Windows (Win32), Linux (GTK4), macOS (Cocoa), Web (WASM), and TUI (cell grid) captures. Captures represent visual evidence across native and host platforms.
- **Example Browser** (`gui_example_browser`) — a branded, in-app launcher for the whole catalog: filter by Apps/Demos/Widgets or search, read each example's summary and docs, preview its screenshot, then launch it, copy its `cargo run` line, or open its source. Headless twin: `mock_example_browser`.
- **[Examples Index](docs/examples-index.md)** — Text index of every runnable example: native `gui_*` binary, headless `mock_*` twin, source links, and how to run them.
- **[Documentation Map](docs/README.md)** — Central index of all architectural specifications, developer guides, and PRDs.

### Widget basics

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

### Data widgets

- `gui_widget_data_list`
- `gui_widget_data_grid`

### Rendering / graphics

- `gui_widget_vulkan_canvas`
  - Real Vulkan path: `cargo run --features <backend-feature>,vulkan-demo --example gui_widget_vulkan_canvas`

### Events and menus

- `gui_event_dispatch`
- `gui_menu_example`

### App-style demo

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
- `gui_taborder` — CAP-002 focus traversal over a small form: creation-order tab order that skips disabled widgets, non-focusable kinds, and `set_focusable(false)` overrides, with a live status line and focus-event log. Headless twin: `mock_taborder`.
- `gui_keyboard` — CAP-002c keyboard/IME stream: focus the message field and watch `KeyDown` → `Char` → `KeyUp` ordering, `CompositionChanged` preedits, commits, and contract guards in the log and counters. Headless twin: `mock_keyboard`.
- `gui_access` — CAP-001 accessibility inspector: every control carries an accessible name/description through the shared API, and the readout shows role, announced name, projected state, and action vocabulary — the Delete row flips live as the disable toggle drives `set_enabled`. Headless twin: `mock_access`.
- `gui_artprov` — CAP-004d stock art provider: role icons resolved per DPI variant (small/large at 2x) and theme mode (light/dark), Light/Dark buttons that re-resolve every preview, and ten native-tier probes that show real system icons (Win32 `SHGetStockIconInfo` shell art plus the legacy `IDI_QUESTION` resource, GTK icon theme with symbolic fallbacks, Cocoa SF Symbols with `NSImageName*` fallbacks) or the typed `UnsupportedCapability` message. Headless twin: `mock_artprov`.

## Contributing

`native-gui` is built in the open, and contributions are what turn a solid core into the definitive native-GUI layer for Rust. Great first steps:

Start here:

- `CONTRIBUTING.md` for workflow and validation checks.
- `docs/roadmaps/product-improvements-roadmap.md` for milestone-level implementation plans.
- `docs/roadmaps/widget-expansion-roadmap.md` for doc-first widget design and parity expectations.
- `.github/ISSUE_TEMPLATE/feature-epic.yml` and `.github/ISSUE_TEMPLATE/backend-parity.yml` for structured issue intake.

- 🍎 **Refine the macOS (Cocoa) backend** — modern `objc2` AppKit backend is shipped; help expand live interaction coverage and Apple-host verification.
- ➕ **Add a shared widget** — follow the doc-first pattern in `docs/roadmaps/widget-expansion-roadmap.md`; every new widget ships with a GTK + Win32 + Mock implementation, a `gui_*` example, and Mock unit/functional tests.
- 🧪 **Expand test coverage** — functional tests for the headless `Mock` backend run in CI and are a low-friction, high-impact way to contribute.
- 📚 **Improve docs & examples** — polish the tutorial, expand the widget reference, and grow the screenshot gallery.
- 🐛 **Report & fix issues** — cross-platform regressions are the most valuable fixes.

We follow the **doc-first** workflow: design the widget in the roadmap, then implement across backends with examples and tests. Read `docs/quality/test-plan.md` and `docs/guides/tutorial.md` to get up to speed.

### Sponsorships & funding

This project is **MIT licensed**. You do not need a service subscription or
donation to use it commercially.

**Support the open-source work.** Voluntary tips and sponsorships help sustain
Chris Liebert's maintenance, tests, documentation, and backend work. Payment
links are being set up; see the
[donations and sponsorship guide](docs/business/donations-and-sponsorship.md)
for current status, or [contact Chris](https://github.com/chrisliebert/native-gui-rs/issues).
Donations do not buy support commitments or priority fixes.

### Native GUI Assurance: commercial engineering help

**Open-source freedom. A commercial engineering partnership.**

Need help evaluating Native GUI, preparing a release, investigating an integration issue,
or funding a capability your application needs? **Chris Liebert** is developing
[Native GUI Assurance](docs/business/native-gui-assurance.md) around four scoped offers:

- **Readiness Review:** assess platform fit, essential workflows, and adoption risks.
- **Team:** agreed issue triage and engineering guidance.
- **Release:** scoped validation, migration review, and maintenance assessment.
- **Sponsored Engineering:** separately quoted work with milestones and acceptance evidence.

[Email Chris at https://github.com/chrisliebert/native-gui-rs/issues](https://github.com/chrisliebert/native-gui-rs/issues) to discuss your
application, target platforms, and timeline. Pricing is quote-based; availability,
coverage, and any response commitments require agreement. No blanket parity,
certification, guaranteed fixes, or 24/7 coverage is implied.

**You pay for assistance, not permission:** the MIT core remains available for
commercial use whether or not you buy Assurance.

## License

MIT © `native-gui` contributors.

### Tool binary

- `gui_builder_app` — MVP WYSIWYG-style builder with live preview, generated code, and JSON save/load
  - Run: `cargo run --features <backend-feature> --bin gui_builder_app`

### Styling demo

- `gui_widget_background_colors` — per-widget background styling through the shared API
- `gui_widget_theme` — resolved theme tokens applied natively: dark/light switch, typography, and per-widget overrides

### Headless coverage

Per-widget headless coverage lives in the test suite — `#[cfg(test)]` modules in `crates/*/src/` and Mock functional tests in `crates/native-gui/tests/functional_flow.rs`. App-style examples also ship headless walkthrough binaries (`mock_todo_board`, `mock_file_manager`, `mock_notepad`, `mock_calculator`, `mock_wysiwyg_editor`, `mock_controls_lab`, `mock_preferences`, `mock_wizard`, `mock_calendar_planner`, `mock_spreadsheet`, `mock_folder_watcher`, `mock_download_manager`, `mock_socket_chat`, `mock_background_tasks`, `mock_ui_macro`, `mock_i18n`, `mock_taborder`, `mock_keyboard`, `mock_access`, `mock_artprov`, `mock_paint`, `mock_photo_gallery`) — run them with `./scripts/run_mock_widget_examples.sh`.

Tip: run all native examples with `./scripts/run_widget_examples.sh`.

### Example matrix

| Example | Purpose | Backends |
|---|---|---|
| `gui_multi_widget` | Generic multi-widget baseline | GTK, Win32 |
| `gui_spin_control` | Spin checkbox + speed selector pattern | GTK, Win32 |
| `gui_widget_vulkan_canvas` | Vulkan host canvas and renderer integration | GTK, Win32 (`vulkan-demo` for animated cube) |
| `gui_widget_metal_canvas` | Apple Metal host canvas and cube renderer integration | Cocoa (+ Mock twin) |
| `gui_gpu_paint` | Interactive hardware-accelerated 3D GPU viewport (Metal on macOS, Vulkan on Win32/GTK) | Cocoa, GTK, Win32 |
| `gui_builder_app` (`--bin`) | MVP GUI builder with live preview, generated Rust UI code, and JSON save/load | GTK, Win32 |
| `gui_todo_board` | Kanban TODO app template (shared core, persistence, menus) | GTK, Win32 (+ Mock twin) |
| `gui_file_manager` | Cross-platform file manager (shared core, native menus, OS trash) | GTK, Win32 (+ Mock twin) |
| `gui_markdown_editor` | Live-rendered Markdown editor (RichText, styles, image paste, drag & drop) | GTK, Win32 (+ Mock twin) |
| `gui_text_editor` | Minimal text editor app template (shared core, menus, open/save) | GTK, Win32 (+ Mock twin) |
| `gui_wysiwyg_editor` | WYSIWYG designer shell (Canvas placement/selection, widget tree, inspector, JSON design docs) | GTK, Win32 (+ Mock twin) |
| `gui_example_browser` | Branded launcher: browse, read about, preview, and launch every example | GTK (+ Mock twin) |
| `gui_controls_lab` | Controls lab (searchable catalog, live preview, inspector, event log) | GTK, Win32 (+ Mock twin) |
| `gui_preferences` | Preferences dialog (tabbed settings, collapsible advanced, validation, persistence) | GTK, Win32 (+ Mock twin) |
| `gui_wizard` | Setup wizard: per-page validation, blocked navigation, conditional routing, review/commit with masked summary (composition only) | GTK, Win32 (+ Mock twin) |
| `gui_calendar_planner` | DatePicker-driven appointments with validated editing and persistence | GTK, Win32 (+ Mock twin) |
| `gui_spreadsheet` | Editable sheet: inline text/number/checkbox editors, commit/cancel, header and totals formatting, computed totals | GTK, Win32 (+ Mock twin) |
| `gui_folder_watcher` | Debounced folder-change stream into a live log via `UiProxy` (pause/resume, coalescing, stale rejection) | GTK, Win32 (+ Mock twin) |
| `gui_download_manager` | HTTP downloads through `UiProxy`: byte/percent progress, cancel/retry with partial-file cleanup, persisted completed list (std-only demo server) | GTK, Win32 (+ Mock twin) |
| `gui_socket_chat` | Event-driven TCP chat via `UiProxy` against an in-process echo server: status, Disconnect/Reconnect, transcript surviving reconnects | GTK, Win32 (+ Mock twin) |
| `gui_drawing_board` | Raster drawing editor: tools, brush size, palette, retained canvas surface, undo/redo, Save/Save As, close guard | GTK, Win32 (+ Mock twin) |
| `gui_photo_gallery` | Photo lighttable: paged thumbnails, filters/search/sorts, ratings/favorites, viewer, slideshow, inspector | GTK, Win32 (+ Mock twin) |
| `gui_background_tasks` | Worker threads post progress through `UiProxy` (non-blocking, cancellable) | Win32 (+ Mock twin) |
| `gui_taborder` | Focus traversal: creation order, disabled/non-focusable skipping, overrides, wrap-around | GTK, Win32 (+ Mock twin) |
| `gui_keyboard` | Keyboard/IME event stream: `KeyDown` → `Char` → `KeyUp`, preedits, commits, guards | GTK, Win32 (+ Mock twin) |
| `gui_access` | Accessibility inspector: names/roles/state over real controls, live state flips | GTK, Win32 (+ Mock twin) |
| `gui_artprov` | Stock art provider: role icons per DPI variant and theme mode, native system-icon tier with typed capability gaps | GTK, Win32 (+ Mock twin) |
| `gui_event_dispatch` | Event polling and dispatch flow | GTK, Win32 |
| `gui_menu_example` | Native menu and menu-item callbacks | GTK, Win32 |
| `gui_widget_data_list` | Data list population/updates | GTK, Win32 |
| `gui_widget_data_grid` | Interactive task table with filtering, sorting, selection, and activation | GTK, Win32 (+ Mock twin) |
| `gui_widget_toolbar` | Tool strip: art-provider icons with icon/text display modes, separators, radio group, dropdown and disabled tools, programmatic state, hover and right-click events | Win32, GTK (+ Mock twin) |
| `gui_widget_theme` | Theme tokens applied natively: dark/light switch, typography, per-widget overrides | GTK, Win32 |

### Run tests (portable)

```bash
cargo test
```

### Run the headless widget matrix

```bash
cargo nextest run --profile ci
```

This runs the Mock-backend unit and functional tests that cover every widget kind (see `docs/quality/testing-matrix.md`).

### Automated screenshots for docs

Generate screenshots for every native `gui_widget_*` example and save them under `docs/screenshots/widgets`:

```bash
./scripts/capture_gui_widget_screenshots.sh
```

Useful options:

```bash
./scripts/capture_gui_widget_screenshots.sh --output-dir docs/screenshots/widgets --delay 3
./scripts/capture_gui_widget_screenshots.sh --feature gtk-backend
```

Notes:
- On headless Linux CI, the script auto-uses `xvfb-run` when `DISPLAY` is not set.
- Requires one screenshot tool: `import` (ImageMagick), `scrot`, or `gnome-screenshot`.
- For each example it runs `cargo run`, captures a screenshot, then sends a graceful stop signal automatically.

The Web and TUI lanes write to their own roots and are serialized with the
desktop capture scripts; see the
[TUI and Web screenshot capture contract](docs/design/tui-and-wasm-screenshot-contract.md):

```bash
./scripts/capture_web_screenshots.sh   # docs/screenshots/web/{apps,demos,widgets}
./scripts/capture_tui_screenshots.sh   # docs/screenshots/tui/{apps,demos,widgets} (B-1190)
```

### Native examples (shared code)

```bash
cargo run --features cocoa-backend --example gui_widget_background_colors
cargo run --features windows-backend --example gui_widget_background_colors
cargo run --features gtk-backend --example gui_widget_background_colors
```

### Per-widget native examples (shared code)

Same example source works on all native backends. Run with the feature for your platform:

```bash
cargo run --features windows-backend --example gui_multi_widget
cargo run --features windows-backend --example gui_widget_window
cargo run --features windows-backend --example gui_widget_container
cargo run --features windows-backend --example gui_widget_container_scroll
cargo run --features windows-backend --example gui_widget_label
cargo run --features windows-backend --example gui_widget_button
cargo run --features windows-backend --example gui_widget_radio_button
cargo run --features windows-backend --example gui_widget_slider
cargo run --features windows-backend --example gui_widget_spin_box
cargo run --features windows-backend --example gui_widget_separator
cargo run --features windows-backend --example gui_widget_group_box
cargo run --features windows-backend --example gui_widget_tabs
cargo run --features windows-backend --example gui_widget_image
cargo run --features windows-backend --example gui_widget_date_picker
cargo run --features windows-backend --example gui_widget_link_label
cargo run --features windows-backend --example gui_widget_list_view
cargo run --features windows-backend --example gui_widget_tree_view
cargo run --features windows-backend --example gui_widget_split_pane
cargo run --features windows-backend --example gui_widget_file_chooser_dialog
cargo run --features windows-backend --example gui_widget_alert_dialog
cargo run --features windows-backend --example gui_widget_text_input
cargo run --features windows-backend --example gui_widget_text_area
cargo run --features windows-backend --example gui_widget_vulkan_canvas
# Animated Vulkan cube renderer path:
cargo run --features windows-backend,vulkan-demo --example gui_widget_vulkan_canvas
cargo run --features windows-backend --example gui_widget_checkbox
cargo run --features windows-backend --example gui_widget_combo_box
cargo run --features windows-backend --example gui_spin_control
cargo run --features windows-backend --example gui_widget_progress_bar
cargo run --features windows-backend --example gui_widget_data_list
cargo run --features windows-backend --example gui_widget_data_grid
cargo run --features windows-backend --example gui_widget_container_directions
cargo run --features windows-backend --example gui_menu_example
cargo run --features windows-backend --example gui_event_dispatch
cargo run --features windows-backend --example gui_calculator
```

```bash
cargo run --features gtk-backend --example gui_multi_widget
cargo run --features gtk-backend --example gui_widget_window
cargo run --features gtk-backend --example gui_widget_container
cargo run --features gtk-backend --example gui_widget_container_scroll
cargo run --features gtk-backend --example gui_widget_label
cargo run --features gtk-backend --example gui_widget_button
cargo run --features gtk-backend --example gui_widget_radio_button
cargo run --features gtk-backend --example gui_widget_slider
cargo run --features gtk-backend --example gui_widget_spin_box
cargo run --features gtk-backend --example gui_widget_separator
cargo run --features gtk-backend --example gui_widget_group_box
cargo run --features gtk-backend --example gui_widget_tabs
cargo run --features gtk-backend --example gui_widget_image
cargo run --features gtk-backend --example gui_widget_date_picker
cargo run --features gtk-backend --example gui_widget_link_label
cargo run --features gtk-backend --example gui_widget_list_view
cargo run --features gtk-backend --example gui_widget_tree_view
cargo run --features gtk-backend --example gui_widget_split_pane
cargo run --features gtk-backend --example gui_widget_file_chooser_dialog
cargo run --features gtk-backend --example gui_widget_alert_dialog
cargo run --features gtk-backend --example gui_widget_text_input
cargo run --features gtk-backend --example gui_widget_text_area
cargo run --features gtk-backend --example gui_widget_vulkan_canvas
# Animated Vulkan cube renderer path:
cargo run --features gtk-backend,vulkan-demo --example gui_widget_vulkan_canvas
cargo run --features gtk-backend --example gui_widget_checkbox
cargo run --features gtk-backend --example gui_widget_combo_box
cargo run --features gtk-backend --example gui_spin_control
cargo run --features gtk-backend --example gui_widget_progress_bar
cargo run --features gtk-backend --example gui_widget_data_list
cargo run --features gtk-backend --example gui_widget_data_grid
cargo run --features gtk-backend --example gui_widget_container_directions
cargo run --features gtk-backend --example gui_menu_example
cargo run --features gtk-backend --example gui_event_dispatch
cargo run --features gtk-backend --example gui_calculator
```

Or run them all in sequence on Windows:

```powershell
powershell -ExecutionPolicy Bypass -File .\scripts\run_windows_widget_examples.ps1
```

```bat
scripts\run_windows_widget_examples.bat
```

Or run the event-dispatch example with platform auto-detection:

```bash
./scripts/run_event_dispatch_example.sh
```

### Run all per-widget native examples (current platform)

```bash
./scripts/run_widget_examples.sh
```

## CI coverage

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

### Local checks before a pull request

See [Contributing](#contributing) for where to start. Before opening a pull request, run the same checks locally:

```bash
cargo nextest run --profile ci
cargo check --examples
cargo fmt --all -- --check
cargo clippy --all-targets
```

Linux (GTK backend), when GTK4 dev libs are available:

```bash
cargo check --examples --features gtk-backend
bash scripts/run_widget_examples_headless.sh
```

On Windows, also run:

```bash
cargo check --examples --features windows-backend
cargo nextest run --profile ci --no-default-features --features windows-backend
powershell -ExecutionPolicy Bypass -File .\scripts\run_windows_widget_examples.ps1
```

On macOS, also run:

```bash
cargo check --examples --features cocoa-backend
cargo test --features cocoa-backend --lib
```

## Notes

- Native backends are feature-gated to keep default builds portable.
- The GTK backend requires GTK4 development libraries installed on Linux.
- The Win32 backend is compiled only on Windows targets.
- The Cocoa backend requires macOS and the `cocoa-backend` feature.

## Additional docs

- [Changelog](CHANGELOG.md)
- [Tutorial](docs/guides/tutorial.md)
- [Embedding Guide](docs/guides/embedding-native-gui.md)
- [User Stories](docs/prds/user-stories.md)
- [Test Plan](docs/quality/test-plan.md)
- [Widget Reference](docs/reference/widget-reference.md)
- [Screenshot Gallery](docs/screenshot-gallery.md)
- [Examples Index](docs/examples-index.md)
- [Widget Expansion Roadmap](docs/roadmaps/widget-expansion-roadmap.md)
- [Release Checklist](docs/quality/release-checklist.md)
