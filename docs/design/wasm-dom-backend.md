# Specification: Native GUI WebAssembly/DOM Backend (`native-gui-web`)

> **Spec type:** Architecture & Platform Extension Contract  
> **Date:** 2026-10-16 UTC. **Author:** Antigravity.  
> **Decision owner:** Native GUI maintainer.  
> **Status:** Design baseline established for Epic B-1166 (`WASM-001`–`WASM-005`); `crates/native-gui-web` has since shipped across all 34 `WidgetKind` variants with host DOM contract tests, `wasm32` compile verification, and Web gallery captures (with `crates/native-gui-tui` also shipped in the workspace).
> **Companions:** Active Backlog, [PRD v1.0](../prds/prd-core.md), [Owned Layout Engine Spec](owned-layout-engine.md), [Testing Matrix](../quality/testing-matrix.md), [Architecture Reference](../reference/architecture.md).

---

## 1. Executive Summary & Purpose

Native GUI is designed around the core principle:
> *"Write once. Ship native. Test anywhere."* — genuine native controls without webview shells or custom-drawn canvas imitations.

In a web browser environment, **semantic HTML5 DOM elements styled by the platform user-agent are the authentic native controls**. An `<input type="text">` or `<button>` rendered in Safari on macOS uses AppKit drawing primitives; rendered in Edge on Windows, it uses Fluent WinUI drawing; rendered on Shell/Android, it uses Material system controls.

Adding an official WebAssembly backend (`native-gui-web`) provides three transformative capabilities:
1. **Zero-Install Interactive Showcase:** The entire 34-widget catalog and flagship examples (CSV Workbench, SQLite Explorer, Controls Lab) can be hosted online on GitHub Pages/Cloudflare Workers, allowing prospective users and adopters to interact with Native GUI apps directly in their browser without installing Rust, GTK, or MSVC toolchains.
2. **Headless Browser CI Validation:** Enables headless browser verification (`wasm-pack test --headless --shell`) verifying event dispatch, DOM mutations, and layout geometry alongside the existing headless `MockBackend`.
3. **Write-Once Web Distribution:** Applications authored against the backend-agnostic `Ui<B>` API gain zero-cost deployment to the web as lightweight single-page applications without altering application state, layout, or event-handling code.

---

## 2. Architectural Principles & Boundaries

### 2.1 In Scope
- Compilation to standard `wasm32-unknown-unknown` via `wasm-bindgen` and `web-sys`.
- Mapping of all 34 `WidgetKind` variants to semantic HTML5 elements or standard Web Component composites.
- Integration with Native GUI’s owned zero-dependency layout engine (`TextMeasure` via DOM/Canvas text measurement and pixel/flex application).
- Non-blocking browser event loop pump driven by `requestAnimationFrame` and DOM `EventTarget` listeners.
- Event-driven modal dialogs (`<dialog>`, `<input type="file">`, `<input type="color">`) conforming to `UiEvent::SelectionChanged` and `UiEvent::ColorSelected`.
- 2D Canvas context rendering via `CanvasRenderingContext2D` for `WidgetKind::Canvas`.
- WebGPU / WebGL2 context export for `WidgetKind::VulkanCanvas` and `WidgetKind::MetalCanvas` degradation.
- Clipboard read/write via the asynchronous Web Clipboard API.

### 2.2 Explicit Non-Goals
- **No Virtual DOM or Reconciliation Engine:** Direct DOM element creation and in-place property mutation matching the imperative `Ui::set_*` operational contract.
- **No CSS Framework or Custom Styling Dialect:** Default styling relies on browser native user-agent stylesheets (`system-ui` fonts, native form controls) with high-contrast and `prefers-color-scheme` support.
- **No Synchronous Main-Thread Blocking:** The browser forbids blocking the UI thread (e.g. `std::thread::sleep`, synchronous `while` loops); the runner yields cooperatively to the browser task queue.

---

## 3. Crate Topology & Dependencies

```
crates/
├── native-gui-core/        (zero external dependencies; pure Rust)
├── native-gui-mock/        (in-memory headless test backend)
├── native-gui-gtk/         (Linux GTK4 backend)
├── native-gui-win32/       (Windows Win32 backend)
├── native-gui-cocoa/       (macOS AppKit backend)
└── native-gui-web/         (NEW: WebAssembly / HTML5 DOM backend)
```

*(Historical `WASM-001` proposal layout; the shipped workspace also includes `crates/native-gui-tui/`, and the shipped `crates/native-gui-web/Cargo.toml` uses `version.workspace = true`, `edition.workspace = true`, and expanded `web-sys` features.)*
```toml
[package]
name = "native-gui-web"
version = "0.1.0"
edition = "2021"
license = "MIT"
description = "WebAssembly/HTML5 DOM backend for Native GUI"

[dependencies]
native-gui-core = { path = "../native-gui-core" }
wasm-bindgen = "0.2"
js-sys = "0.3"

[dependencies.web-sys]
version = "0.3"
features = [
  "Document",
  "Element",
  "HtmlElement",
  "Window",
  "HtmlButtonElement",
  "HtmlInputElement",
  "HtmlTextAreaElement",
  "HtmlSelectElement",
  "HtmlOptionElement",
  "HtmlProgressElement",
  "HtmlDialogElement",
  "HtmlCanvasElement",
  "CanvasRenderingContext2d",
  "DomRect",
  "Event",
  "MouseEvent",
  "KeyboardEvent",
  "InputEvent",
  "Clipboard",
  "Navigator",
]
```

---

## 4. Widget-to-DOM Semantic Mapping Contract

Every widget in Native GUI maps to a standard HTML element maintaining full accessibility (ARIA roles) and native platform behavior:

| `WidgetKind` | HTML Element / Structure | Attributes / Styling | Native Interaction & Events |
|---|---|---|---|
| `Window` | `<div class="ng-window">` | `role="application"`, mounted to host container or `document.body` | Emits `WindowResized`, `WindowClosed` |
| `Container` | `<div class="ng-container">` | `display: flex; flex-direction: column \| row; gap: Npx;` | Structural layout grouping |
| `Label` | `<span>` or `<label>` | `white-space: pre-wrap;` | Read-only text presentation |
| `Button` | `<button type="button">` | `ng-button` | Native button shell, space/enter activation, `Clicked` |
| `RadioButton` | `<input type="radio">` | Grouped via `name="ng-radio-{parent_id}"` | `Clicked`, mutually exclusive toggle |
| `Checkbox` | `<input type="checkbox">` | `ng-checkbox` | `Toggled { checked }`, native tri-state support |
| `Slider` | `<input type="range">` | `min`, `max`, `step` | Real-time scrubber input, `ValueChanged` |
| `SpinBox` | `<input type="number">` | Numeric stepper controls | Stepper arrows + typed input, `ValueChanged` |
| `Separator` | `<hr>` | Native thematic divider | Visual separator rule |
| `GroupBox` | `<fieldset>` + `<legend>` | Accessible group border | Accessible frame containment |
| `Tabs` | `<div role="tablist">` + tabs | Buttons + panel containers | Tab switching, `SelectionChanged` |
| `Image` | `<img loading="lazy">` | Encoded object URL / data URI | Natural dimension reporting, aspect fit |
| `DatePicker` / `Calendar` | `<input type="date">` | Browser native calendar picker popup | Platform date sheet selection |
| `LinkLabel` | `<a target="_blank">` | Standard hyperlink behavior | URL navigation, `Clicked` |
| `ListView` / `DataList` | `<select size="N">` or `<ul>` | Virtualized scroll container | Single/multi selection, `SelectionChanged` |
| `TreeView` | `<details>`/`<summary>` or ARIA tree | Nested tree disclosure items | Expansion, selection, keyboard traversal |
| `SplitPane` | Flex container with gutter | Draggable split bar with pointer capture | Resizable split layout |
| `FileChooserDialog` | `<input type="file">` (hidden) | Triggered via `.click()` on demand | `SelectionChanged { selected: Some(path) }` |
| `AlertDialog` | `<dialog>` element | Modal presentation via `.showModal()` | Backdrop, Enter/Esc dismissal |
| `TextInput` | `<input type="text">` | Native caret, virtual keyboard, IME | `TextChanged`, selection ranges, placeholder |
| `TextArea` | `<textarea>` | Multiline text editor | Word wrap, scrolling, `TextChanged` |
| `ProgressBar` | `<progress value="..." max="...">` | Browser native progress indicator | Indeterminate / determinate progress |
| `ComboBox` | `<select>` + `<option>` | Native dropdown menu picker | `SelectionChanged` |
| `MultiSelect` | `<select class="ng-multi-select" size="8" multiple>` | Scrollable multi-option list | Multi-item selection, `MultiSelectionChanged` |
| `DataGrid` | `<table>` with virtualized tbody | Column headers, row click, selection cells | Tabular data display and cell editing |
| `Canvas` | `<canvas>` | Hardware-accelerated 2D context | 2D path rendering, line/rect/arc/text |
| `VulkanCanvas` / `MetalCanvas` | `<canvas>` (WebGPU / WebGL2) | Canvas context export or typed refusal | High-performance 3D/shader surface |
| `ColorDialog` | `<input type="color">` | Browser native OS color picker dialog | `ColorSelected`, live `ColorChanged` |
| `FontDialog` | `<dialog>` with system font picker | Font family, size, and weight selectors | `FontSelected` |
| `Toolbar` | `<div role="toolbar">` | Icon buttons, separators, toggle tools | Action activation, tool hover |
| `RichText` | `<div contenteditable="false">` | Inline styled `<span>` runs | Styled document formatting |

---

## 5. Layout & Geometry Synchronization

Native GUI's layout system relies on a two-phase contract:
1. **Measurement (`TextMeasure`):** Intrinsic sizing of text-bearing controls before container packing.
2. **Allocation:** Computing exact bounding boxes (`Rect { x, y, width, height }`) via the owned layout engine.

### 5.1 DOM Text Measurement (`TextMeasure::measure_text`)
To ensure pixel-accurate measurement in the browser, `WebBackend` implements `TextMeasure`:
- An off-screen hidden measuring `<span>` with identical CSS font properties (`font-family: system-ui; font-size: 13px;`) is populated with the widget text.
- Alternatively, for single-line labels, `OffscreenCanvas.getContext("2d").measureText()` provides zero-reflow sub-millisecond font bounding metrics (`actualBoundingBoxAscent` + `actualBoundingBoxDescent`).
- The measured dimensions are fed into the layout engine's available space solver.

### 5.2 Geometry Application
Once the layout engine resolves child geometries:
- **Absolute Positioning Mode (Bisimulation Baseline):**
  ```css
  position: absolute;
  left: calc(var(--x) * 1px);
  top: calc(var(--y) * 1px);
  width: calc(var(--w) * 1px);
  height: calc(var(--h) * 1px);
  box-sizing: border-box;
  ```
- **Flexbox Mode (Responsive Web Layout):** Containers configure standard CSS flex properties (`display: flex; flex-direction: column; gap: 8px; flex-grow: 1;`), enabling fluid resize within browser viewport dimensions.

---

## 6. Event Loop & Execution Model

The browser controls the thread lifecycle. Blocking `while` loops or synchronous thread sleep freeze the tab and are forbidden by the runtime.

### 6.1 Non-Blocking Animation Pump
The application runner uses the browser's `requestAnimationFrame` loop:

```rust
pub struct WebBackend {
    elements: HashMap<WidgetId, web_sys::HtmlElement>,
    event_queue: Rc<RefCell<VecDeque<UiEvent>>>,
    document: web_sys::Document,
    window: web_sys::Window,
}

impl WebBackend {
    pub fn pump_events(&mut self) -> Option<UiEvent> {
        self.event_queue.borrow_mut().pop_front()
    }
}

pub fn run_web<F>(mut ui: Ui<WebBackend>, mut update_fn: F)
where
    F: FnMut(&mut Ui<WebBackend>, UiEvent) -> LoopFlow + 'static,
{
    let f = Rc::new(RefCell::new(None));
    let g = f.clone();

    *g.borrow_mut() = Some(Closure::wrap(Box::new(move || {
        while let Some(event) = ui.backend_mut().pump_events() {
            if update_fn(&mut ui, event) == LoopFlow::Exit {
                return;
            }
        }
        
        // Request next frame
        web_sys::window()
            .expect("window")
            .request_animation_frame(f.borrow().as_ref().unwrap().as_ref().unchecked_ref())
            .expect("raf");
    }) as Box<dyn FnMut()>));

    web_sys::window()
        .expect("window")
        .request_animation_frame(g.borrow().as_ref().unwrap().as_ref().unchecked_ref())
        .expect("raf");
}
```

### 6.2 DOM Event Listeners
When a widget is created:
- A `click` event listener is attached to buttons, checkboxes, and links.
- An `input` event listener is attached to text fields and sliders for real-time `TextChanged` and `ValueChanged` updates.
- A `keydown` listener intercepts global accelerators (`Ctrl+S`, `Escape`, `Enter`).
- All callbacks push standard, backend-agnostic `UiEvent` variants into the shared `event_queue`.

---

## 7. Modal Dialogs & Async Interactions

Desktop APIs traditionally present dialogs via blocking modal loops (`win32::MessageBox`, `cocoa::runModal`). In WASM:
- **`AlertDialog`:** Realized via HTML5 `<dialog>` element. Calling `ui.set_alert_level` configures severity icons, and triggering the dialog calls `.showModal()`. Backdrop click or form submit dispatches `UiEvent::Clicked`.
- **`FileChooserDialog`:** Spawns a hidden `<input type="file">`. The `.click()` method triggers the browser’s native file picker. On selection, the `FileReader` API reads the file buffer, and `UiEvent::SelectionChanged { selected: Some(file.name()), index: None }` is dispatched.

---

## 8. Application Host Services and Full-Stack Mode (`HOST-001`)

The Web backend remains the rendering backend. A separate, optional **application
host** supplies domain operations so the same UI can run standalone or against a
BFF/MCP service layer. MCP is never implemented as a `Backend`: it is an
asynchronous tool protocol, while `Backend` is a synchronous, local, thread-affine
rendering contract.

### 8.1 Deployment modes

| Mode | UI / events | Application services | Wasm artifact |
|---|---|---|---|
| Standalone | Browser (`Ui<WebBackend>`) | `LocalHost` (Rust) or a page-local JS host | One |
| Full stack | Browser (`Ui<WebBackend>`) | Page-injected host → BFF → MCP server(s) | The same one |
| Hybrid | Browser | Local first; remote features enabled after a host handshake | The same one |

The `host` Cargo feature on `native-gui-web` is **opt-in**. `run_web` has no host
dependency; applications that never use services do not compile the bridge.

### 8.2 Host ABI

The page installs `window.nativeGuiHost` before starting the wasm module:

```js
window.nativeGuiHost = {
  mode: "standalone" | "fullstack",
  operations: ["orders.list", "demo.double"],
  label: "local" | "orders-mcp",
  invoke: (operation, argsJson) => Promise<string> | string,
};
```

`argsJson` and the resolved string are JSON text. The Rust side sees only
`AppHost` (`capabilities()` + `invoke()`), so local, BFF, and MCP providers are
interchangeable. When no host is installed, `native-gui-web::js_host()` returns
`None` and the app can fall back to `LocalHost`.

### 8.3 Events and results

Host calls return futures. The event handler starts a call and returns; the
result is mapped to `HostCommand`s (`SetText`, `SetValue`, `SetChecked`,
`SetEnabled`, `SetVisible`) and applied by `HostRunner` on a later tick, after
the event-dispatch pass. Host results are **not** `UiEvent`s, and a JS/network
callback never touches the `Ui` directly. The runner dispatches events through
`Ui::dispatch_events_with`, preserving pre-dispatch layout/focus work, async
command draining, and registered callbacks.

### 8.4 Browser transport

The library ships `web/host.js` with a local adapter and an MCP Streamable-HTTP
adapter (POST JSON-RPC, JSON or SSE responses, `Mcp-Session-Id`, bearer token or
same-origin credentials). A browser cannot use MCP's stdio transport. For
production, prefer a same-origin BFF that owns auth, CORS/CSRF, rate limits, and
tool allowlisting, and talks to MCP over stdio or HTTP. Direct browser-to-MCP is
appropriate for local development or read-only public tools.

### 8.5 Capabilities and degradation

Gate remote-only actions on `HostCapabilities::supports`, not on a compile-time
flag. Start in standalone mode, enable remote features after the host handshake,
and show an offline state if the session drops. Do not silently switch to local
if the remote state may have diverged.

### 8.6 E2E implications

Full-stack tests need an additional settle condition: host calls pending must
reach zero (or the app must emit an explicit settled signal) before assertions.
`MockHost` covers deterministic service responses; a fixture MCP server/BFF
covers the transport lane. Keep the domain-service MCP surface separate from the
UI-automation MCP/e2e surface.

## 9. Verification & CI Strategy

1. **Unit & Contract Tests:**
   Executed in CI using `wasm-pack test --headless --shell --firefox` testing:
   - Widget creation, tree parentage, and DOM hierarchy reflection.
   - Property mutation round-trips (`ui.set_text`, `ui.set_checked`).
   - Synthetic event dispatch (`click()`, `input()`) matching `MockBackend` contract assertions.
2. **Interactive Showcase Deployment:**
   - Automated GitHub Actions step compiling `apps/native-gui-examples` to WASM.
   - Bundling with a lightweight HTML/CSS shell and publishing to GitHub Pages under `/examples`.

---

## 10. Implementation Roadmap & Backlog Breakdown

The implementation of `native-gui-web` is structured into 5 sequential, reviewable milestones tracked under Epic **B-1166**:

| Milestone | ID | Focus | Deliverables |
|---|---|---|---|
| **M1: Substrate & Mounting** | **B-1167** | Scaffold & Window | `crates/native-gui-web`, `wasm-bindgen`/`web-sys` wiring, root DOM mounting, `Window` and `Container` hierarchy. |
| **M2: Form Controls & Pump** | **B-1168** | Basic Widgets & Events | `Button`, `Label`, `TextInput`, `TextArea`, `Checkbox`, `Slider`, `ProgressBar`; DOM listener event queue, non-blocking rAF pump. |
| **M3: Layout & Text Measurement** | **B-1169** | Owned Layout Integration | `TextMeasure` DOM/Canvas measurement implementation, flex/absolute geometry synchronization, window resize listener. |
| **M4: Collections, Dialogs & Canvas** | **B-1170** | Advanced Controls | `Tabs`, `SplitPane`, `ListView`, `DataGrid`, `<dialog>` modal alerts, `<input type="file">`, and HTML5 2D `Canvas` renderer. |
| **M5: Web Harness & Live Showcase** | **B-1171** | CI & Showcase Delivery | `wasm-pack test --headless` CI test lane, web example browser bundle, GitHub Pages live documentation deployment. |

