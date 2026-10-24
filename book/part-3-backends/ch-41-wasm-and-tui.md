# Chapter 41 — Beyond the Desktop: WebAssembly and the Terminal

![Chapter 41 Illustration](../media/ch41-1792464477455-2d6ed7ce.jpg)

> **The Roots of the World Tree**  
> *Around a council table in a stone chamber, delegates study an open codex illustrating the vast roots and canopy of the World Tree. Through an arched window under a crescent moon, the ancient tree itself glows with emerald light from within its hollow trunk. On the wooden board lie an hourglass, burned candles, keys, and maps, while the margin inscription observes: "They agreed but the tree remembers. No one leaves with both hands empty."*
>
> **The Engineering Reality**  
> Although Native GUI is built for desktop operating systems, its architecture extends far beyond traditional desktop windows. Chapter 41 explores taking the Native GUI contract to WebAssembly via the browser DOM (`native-gui-web`) and terminal emulators via ANSI text surfaces (`native-gui-tui`), demonstrating how the same widget tree and event semantics can flourish across entirely different environments.

A window is not a requirement of the seam (the `Backend` trait). It is a requirement of
the applications this book has taught so far. The contract asks a backend to create
widgets, attach them to a hierarchy, apply properties, return normalized `UiEvent`
records, and answer capability queries; nothing in that list presumes a compositor, a
native control library, or even pixels. Two targets outside the desktop trio test that
claim: a browser, where the platform's authentic controls are semantic HTML5 elements,
and a terminal, where the platform's renderer is a grid of character cells. The first
has a working backend in this repository. The second is still in development, but it
now has a working cell-grid backend, a headless capture runner, and a committed
74-cell capture set.

This chapter separates the two. It documents what the Web lane can do today,
what it refuses, and how that refusal is typed. It then records the terminal lane's
current state: the crate, the capture contract, the runner that turns a settled cell
grid into a PNG, and the evidence the committed captures do and do not support.

**In this chapter:**

- The browser as a native platform: why semantic HTML5 controls are the authentic
  controls there.
- The `native-gui-web` crate, its `WebBackend`, and the 33 `WidgetKind` variants it
  creates: 30 authentic HTML controls or structures, 3 labeled capability placeholders
  (`FontDialog`, `VulkanCanvas`, `MetalCanvas`), and the fixed viewport tray stack.
- The cooperative `run_web` event loop, DOM text measurement, CSS geometry, and the
  dialogs and 2D canvas the lane supports.
- Application host services (`HOST-001`): separating domain operations from the
  rendering `Backend` via `native-gui-host`, `AppHost`, and `run_web_with_host`,
  enabling both standalone and full-stack (BFF / MCP) deployments.
- Evidence: contract tests, the wasm32 compile lane, and two complete capture lanes —
  74 Web frames in a 1280 x 800 browser viewport and 74 TUI frames in a 640 x 384
  cell-grid viewport — with committed visual-regression baselines.
- The terminal lane (TUI): in development, with a first-cut cell-grid backend, the
  `tui_capture` runner, the `native-gui-showcase` shared scene builders, committed
  74/74 captures, and labeled degradation frames for capabilities a terminal cannot
  provide.

## The browser is a native platform

It is tempting to call any browser backend a webview by another name. The comparison
fails at the control boundary. A webview hosts a foreign application inside a native
window; the application's pixels are rendered by a browser engine that the application
does not own. The Web lane in this repository does the opposite: it asks the browser for
the controls the browser already has. A `<button>` inherits the user agent's button
chrome, keyboard activation, focus ring, high-contrast handling, and accessibility
tree; an `<input type="checkbox">` is the browser's checkbox, not a painted rectangle
with role metadata attached afterward. That is the same argument the desktop lanes
make: do not imitate the platform's controls, use them.

The implementation lives in `crates/native-gui-web`, a workspace member that compiles
for `wasm32-unknown-unknown`. It depends on `native-gui-core` with default features
disabled, plus `wasm-bindgen`, `js-sys`, and `web-sys`. `WebBackend` implements the
seam's `Backend` trait and the layout engine's `TextMeasure` trait; `backend_name()`
reports `"web"`. The crate's `full` feature mirrors the core widget-family features so a
browser build can compile out families it does not use, exactly as the desktop lanes do.

The facade carries an optional, target-gated `native-gui-web` dependency for wasm32
builds, but it does not re-export `WebBackend`. A browser application imports
`native_gui_web` directly. The wasm32 branch of the repository's demo, mirrored here,
is `crates/native-gui-web/examples/web_demo.rs` (its non-wasm branch prints build
instructions):

```rust
use native_gui_core::widgets::WidgetKind;
use native_gui_core::Ui;
use native_gui_web::{run_web, WebBackend};

fn main() {
    let backend = WebBackend::new();
    let mut ui = Ui::new(backend);
    let win = ui
        .create(WidgetKind::Window, Some("Native GUI Web App"))
        .expect("Failed to create Window");
    let cont = ui
        .create(WidgetKind::Container, None)
        .expect("Failed to create Container");
    let btn = ui
        .create(WidgetKind::Button, Some("Click Me"))
        .expect("Failed to create Button");
    let _ = ui.attach(cont, win);
    let _ = ui.attach(btn, cont);
    let _ = ui.show(win);

    run_web(ui, |_ui, _event| native_gui_core::LoopFlow::Continue);
}
```

The same `Ui<WebBackend>` type is the `Ui<B>` from Part II. The only platform-specific
names in the sample are the crate, the backend constructor, and the runner.

### The widget-to-DOM mapping

`WebBackend::create_widget` now accepts all 33 `WidgetKind` variants in a
default-features build. Thirty create a real HTML control or structure; three
(`FontDialog`, `VulkanCanvas`, and `MetalCanvas`) create the capture contract's
labeled placeholder. In addition, system tray icon requests yield a labeled DOM
placeholder note in a fixed viewport stack (`ng-tray-placeholder-stack`). The
mapping is deliberately semantic: when the platform has an element for the
concept, the backend uses it and lets the user agent own the chrome.

| Web · WASM | TUI · Cell Grid |
|:---:|:---:|
| [![Minimal window on Web (WASM)](../../docs/screenshots/web/widgets/gui_widget_window.png)](../../docs/screenshots/web/widgets/gui_widget_window.png)<br><sub>HTML5 DOM Canvas</sub> | [![Minimal window on TUI (Cell Grid)](../../docs/screenshots/tui/widgets/gui_widget_window.png)](../../docs/screenshots/tui/widgets/gui_widget_window.png)<br><sub>Terminal Cell Grid</sub> |

*Figure 41.1: WebAssembly (DOM) and terminal (cell grid) non-desktop renderers (gui_widget_window).*

| Widget kinds | DOM element(s) | Events forwarded |
|---|---|---|
| `Window` | `div.ng-window` with `role="application"`, appended to `document.body` | `WindowResized` |
| `Container` | `div.ng-container` with flex direction, gap, padding, and overflow | — |
| `Label` | `span.ng-label` | — |
| `Button` | `button[type="button"]` | `Clicked` |
| `TextInput` | `input[type="text"]` | `TextChanged` |
| `TextArea` | `textarea` | `TextChanged` |
| `Checkbox`, `RadioButton` | `label.ng-checkbox` / `label.ng-radio-button` enclosing `input` and `span` with container-scoped grouping (`ng-radio-group-<id>`) and mutual exclusion | `Toggled` |
| `Slider` | `input[type="range"]` | `ValueChanged` |
| `ProgressBar` | `progress` | — |
| `GroupBox` | `fieldset` + `legend` | — |
| `Separator` | `hr` | — |
| `LinkLabel` | `a` | `Clicked` |
| `ComboBox`, `ListView`, `DataList` | `select` + `option` elements | `SelectionChanged` |
| `Tabs` | `div.ng-tabs` with header and content panels | `SelectionChanged` |
| `SplitPane` | `div.ng-split-pane` | — |
| `AlertDialog` | `dialog`; `show` calls `show_modal()` | `Clicked` (dismiss) |
| `FileChooserDialog` | `input[type="file"]` | `SelectionChanged` |
| `ColorDialog` | `input[type="color"]` | `ColorSelected` |
| `Canvas` | `canvas` with a 2D context | — |
| `DataGrid` | `table[role="grid"]` with `tbody`/`tr`/`td` built from `spec.data_grid_rows` | — |
| `TreeView` | nested `ul[role="tree"]` / `li[role="treeitem"]` | — |
| `Calendar` | `div[role="grid"]` month grid | — |
| `Toolbar` | `div[role="toolbar"]` with `<button>` tools | `ToolActivated`, `ToolToggled`, `ToolDropdown` |
| `Image` | `img` (`widgets-media` feature) | — |
| `DatePicker` | `input[type="date"]` | `DateChanged` |
| `SpinBox` | `input[type="number"]` | `ValueChanged` |
| `FontDialog` | labeled, non-interactive placeholder naming the capability and the `Web` lane (browsers expose no native font panel) | — |
| `RichText` | `div` of styled `span` runs and inline `img` elements | — |
| `VulkanCanvas`, `MetalCanvas` | labeled, non-interactive placeholder naming the capability and the `Web` lane | — |

Creation is not the whole contract, but the update path now covers the kinds the
gallery exercises. The setters that once returned `GuiError::UnsupportedWidget` —
`set_data_grid_rows`, `set_tree_items`, `set_image_source`, and `set_date_value` — now
update the DOM through the shared property matrix (`B-1213`). The Web showcase mounts
the shared `native-gui-showcase` builders for all 74 gallery entries (`B-1187`,
`B-1213`…`B-1219`, `B-1223`…`B-1226`), so a capture reflects a full gallery scene rather
than a one-control stand-in.

Two omissions deserve their own sentence because desktop applications notice them
immediately. Menus are recorded — `create_menu`, `create_menu_item`, and their handles
work — but `attach_menu_to_window` and `attach_context_menu` validate the target and
return success without creating a menu surface. A browser application that needs a menu
bar or context menu must supply DOM chrome today. And there is no filesystem:
`data_dir()` returns the nominal path `/local-storage`, so persistence code that calls
`std::fs` will not work on wasm32. Browser storage is the application's decision, not a
path the backend can hand out.

## Running a browser app without blocking the browser

The desktop lanes park the UI thread inside the operating system: `GetMessageW` on
Win32, main-context iteration on GTK4, a run loop on Cocoa. A browser forbids that
shape. A blocking `wait_event` freezes rendering and eventually trips the user agent's
unresponsive-script guard. The Web lane therefore implements `poll_event` (pop one
queued event) and refuses `wait_event` with
`GuiError::Backend("wait_event cannot block synchronously on Web; use pump_events")`.
The consequence is concrete: `Ui::run_until_closed` and `run_until_closed_with` are not
the browser runners, because both call `wait_event`.

`run_web` is the browser runner. On wasm32 it installs a recursive
`requestAnimationFrame` callback. Each frame drains every queued event, invokes your
update closure for each one, and schedules the next frame unless the closure returns
`LoopFlow::Exit`. Event listeners registered by the backend — `click`, `input`,
`change`, and `resize` — push normalized `UiEvent` values into a `VecDeque`. The queue
is the boundary; for the events the backend emits, your update code sees the same
`UiEvent` variants it sees on a desktop lane. On a non-wasm host, `run_web` drains the queue once and returns, which is how the
contract tests drive it without a browser.

Layout follows the same division of labor as the desktop lanes. The shared layout engine
computes a widget's bounds; `set_position` and `set_size` write those bounds as
`position: absolute`, `left`, `top`, `width`, and `height` in CSS pixels with
`box-sizing: border-box`. Containers additionally carry their flex direction, gap,
padding, and overflow so the DOM reflects the container configuration the shared model
holds. `natural_size` asks the browser for `getBoundingClientRect()` on wasm32; when
there is no DOM, or when a widget has text but no box, it falls back to intrinsic text
metrics.

`TextMeasure for WebBackend` does the same two-tier thing. On wasm32 it measures with a
temporary hidden span appended to the document, then removes it. Everywhere else — and
whenever the DOM measurement fails — it uses a fixed intrinsic estimate: a 14 px font at
roughly 8.4 px per character and a 20 px line height, with greedy wrapping at the
available width. That estimate is deliberately simple and deliberately documented here.
It is good enough to make headless tests deterministic; it is not a font engine, and the
browser path is the one that reflects real typography.

Dialogs use the platform's own surfaces. An `AlertDialog` is a `<dialog>`; showing it
calls `show_modal()`. `FileChooserDialog` is an `<input type="file">`, `ColorDialog` is
an `<input type="color">`, and `show_confirm_dialog` delegates to the browser's
`window.confirm`, then queues `UiEvent::DialogResponse` with the answer. `Canvas` is a
real `<canvas>`; `set_size` also sets its backing-store dimensions, and
`set_canvas_scene` validates the scene and renders the supported primitives through
`CanvasRenderingContext2D`. The GPU demos are separate: `draw_demo_cube` returns
`UnsupportedWidget`; `VulkanCanvas` and `MetalCanvas` are accepted by
`create_widget` and render the contract's labeled capability placeholders. A browser
WebGPU or WebGL surface is future work, not a capability the lane claims.

> **Platform note.** The Web lane's event loop is cooperative, not blocking. If you
> write a runner above the shared model, call `poll_event` and yield, or use `run_web`.
> A loop that calls `wait_event` in a browser does not merely spin; it throws the typed
> `GuiError::Backend` and leaves the page unrendered.

## Application host services: Standalone versus Full-Stack (`HOST-001`)

Desktop applications frequently call local operating-system services or perform
background filesystem I/O. In a browser, applications split into two deployment
architectures:

1. **Standalone** — all domain operations run in-page or in the WebAssembly module,
   persisting to browser storage (`localStorage` or IndexedDB). No network service
   is required.
2. **Full stack** — the exact same user interface interacts with a backend-for-frontend
   (BFF), an MCP tool server, or an external API layer.

The architectural decision recorded in `HOST-001` (`docs/decisions/host-001-app-host-service-seam.md`)
is that **a remote service layer is an application service provider, never a rendering
`Backend`.** The `Backend` trait is synchronous, local, thread-affine, and owns DOM
handles; an MCP or BFF service is asynchronous, network-oriented, and session-based.
Making a `Backend`-over-network would turn every widget mutation into a network round
trip and violate the contract's ordering and synchronization invariants.

Instead, the library decouples application services via the leaf crate `native-gui-host`:

- **The `AppHost` trait.** Defines `capabilities() -> HostCapabilities` and
  `invoke(HostCall) -> HostFuture`. Wire arguments and responses are JSON strings,
  avoiding heavy serialization dependencies.
- **Commands, not events.** Handlers invoke host operations (`context.invoke(...)`)
  and yield control back to the UI turn immediately. When the host future resolves,
  the runner converts the response into `HostCommand` mutations (`SetText`, `SetValue`,
  etc.) applied on a subsequent animation tick. Host responses are task results,
  never fake `UiEvent`s, and external async callbacks never touch the `Ui` directly.
- **`native-gui-web` host bridge.** Exposed behind the opt-in `host` feature
  (`native-gui-web/host`), `run_web_with_host` coordinates `WebBackend` event dispatch
  and host-command draining. The page installs a host object on `window.nativeGuiHost`
  before startup. If present, `js_host()` wraps it; otherwise, the app defaults to
  in-process `LocalHost` or `MockHost`.
- **One WASM binary, runtime selection.** Because the bridge is runtime-detected, the
  identical compiled `.wasm` file runs standalone on static file hosting and full-stack
  behind a BFF or MCP gateway without recompilation. MCP's standard child-process stdio
  transport is not browser-reachable; production uses Streamable HTTP through a
  same-origin BFF that handles authentication and tool allowlisting.

## Evidence and limits of the Web lane

The lane's automated evidence is real but narrower than the desktop matrix. On a normal
host, `cargo test -p native-gui-web` runs the backend's unit tests and the
`tests/web_dom_contracts.rs` integration suite; the suite exercises widget lifecycle,
event queueing, geometry recording, container configuration, and the missing-element
guards without a browser. On wasm32, the same file contains `wasm_bindgen_test` cases
that run in a real DOM when you invoke `wasm-pack test --headless` (or the repository's
`scripts/test_web_backend.sh`, which also performs the wasm32 type-check and skips the
browser step when `wasm-pack` is absent). The L0 gate is
`cargo check --target wasm32-unknown-unknown -p native-gui-web --tests --example web_demo`.

The screenshot evidence now covers the full manifest. The generated gallery gives the
Web lane all 74 entries — 36 widget-category entries, 20 demos, and 18 applications —
captured at the fixed 1280 x 800 browser viewport. The full-catalog capture epic
(`B-1181`) is closed: the capture contract (`B-1182`), the full widget creation surface
(`B-1185`), real example mounts (`B-1186`, `B-1187`), capture expansion (`B-1189`), the
capture batches (`B-1193`…`B-1195`), and the CI capture cell (`B-1200`) have all
landed. The committed Web baseline (`docs/screenshots/baselines/web.json`) compares
all 74 frames at a 6-bit pHash tolerance, matching the desktop lanes because browser
anti-aliasing varies across renderers.

Capture coverage is not parity. Cells whose capability the lane cannot implement —
the GPU canvases, tray requests, and OS-dialog placeholders — are labeled degradation
frames under the capture contract, not evidence that the capability works. A Web
capture answers "the lane mounts this example and reaches a settled frame in a browser"
and not "this application runs unchanged in a browser."

Both non-desktop lanes now build scenes through `native-gui-showcase`, a leaf crate
that depends only on `native-gui-core`. It is the single source of truth for the 18
application, 20 demo, and 36 widget gallery builders: the Web showcase delegates to
`build_scene`, and the TUI runner mounts the same builder in-process. The extraction
(`B-1212`, `B-1223`…`B-1226`) removed the duplicate registry that previously let the
lanes drift.

There is also no numbered `MATRIX` cell for the Web lane. The canonical testing matrix
still names seven desktop cells; the Web contract suite and the wasm32 check are
additional lanes in the repository, not rows in that table. Chapter 24 records the
distinction. The book's status language follows it: *substrate* means the crate
implements the seam and has contract evidence; it does not mean the lane is at desktop
parity.

## The terminal lane: in development

The terminal lane is still in development, but its evidence now exists.
`crates/native-gui-tui` contains `TuiBackend`, an in-process cell-grid renderer
implementing `Backend` and `TextMeasure`, with `snapshot_rgba()` returning top-down RGBA
bytes, `save_png` for capture, and an embedded 8 x 16 bitmap font so a frame can be
captured without a TTY. It is a workspace member. `B-1184` has mapped the full
`WidgetKind` catalog: every kind renders a cell-grid representation, and the
capabilities a terminal cannot provide — GPU surfaces and OS file, color, and font
pickers — render the contract's labeled placeholder instead of a fake control. A
visible tray request renders a reserved footer placeholder naming `Tray icon` and the
`TUI` lane rather than falling through to a typed refusal (`B-1192`). Its unit tests
include a catalog-wide render check, the RGBA snapshot, and the PNG encoder. Treat the
API as provisional: this is the first cut of the lane, not its final surface.

```mermaid
flowchart TD
    subgraph CORE["Shared Model (crates/native-gui-core)"]
        UI["Ui<B: Backend>"]
        SPEC["WidgetSpec Graph"]
        LAYOUT["Zero-Dependency Layout (Flex & Grid)"]
        UI --> SPEC
        SPEC --> LAYOUT
    end

    subgraph WEB_BACKEND["crates/native-gui-web (wasm32)"]
        WEB_BE["WebBackend (DOM Mapper)"]
        HTML5["Semantic HTML5 Elements (<button>, <input>, <dialog>)"]
        DOM_MEAS["DOM Text Measurement"]
        RAF["cooperative run_web (requestAnimationFrame)"]
        WEB_BE --> HTML5
        WEB_BE --> DOM_MEAS
        WEB_BE --> RAF
    end

    subgraph TUI_BACKEND["crates/native-gui-tui (terminal)"]
        TUI_BE["TuiBackend (Cell Grid)"]
        GRID["Cell Buffer (80x24 / 640x384)"]
        FONT["Embedded 8x16 Bitmap Font"]
        SNAP["snapshot_rgba() / save_png()"]
        TUI_BE --> GRID
        GRID --> FONT
        FONT --> SNAP
    end

    LAYOUT -->|DOM Geometry| WEB_BE
    LAYOUT -->|Cell Quantization| TUI_BE
```
*Figure 41.2: Beyond the desktop: WebAssembly semantic DOM elements and terminal cell-grid rasterization through the shared layout and widget graph.*

The capture contract (`B-1182`, `docs/design/tui-and-wasm-screenshot-contract.md`) is the
stable part. It fixes the TUI viewport at 80 x 24 cells rasterized at 8 x 16 px per cell
to 640 x 384 px, requires bare-mode mounting of the real example, defines the
`NATIVE_GUI_CAPTURE_READY` and `NATIVE_GUI_CAPTURE_WRITTEN` lines the headless runner
must emit, and restricts labeled placeholders to the capabilities a terminal cannot
represent: GPU surfaces, the tray, and OS file, color, and font dialogs.

The runner is `crates/native-gui-tui/src/bin/tui_capture.rs` (`B-1188`), and
`scripts/capture_tui_screenshots.sh` (`B-1190`) drives it from
`docs/screenshots/manifest.json`. For a gallery id with a shared builder, the runner
mounts `native-gui-showcase` in-process, renders the cell grid twice, and writes the
settled frame as a PNG. For every other id it spawns the real example binary built with
`--features tui-backend`, waits for the example's `NATIVE_GUI_CAPTURE_READY` line,
requires a clean exit and clean stderr, and validates the PNG dimensions against the
reported viewport. The capture batches (`B-1196`…`B-1198`) then captured all 74 cells —
36 widget-category entries, 20 demos, and 18 applications — at exactly 640 x 384.
`B-1199` seeded the TUI visual-regression baseline
(`docs/screenshots/baselines/tui.json`) at a zero-bit pHash threshold because the
cell-grid raster is deterministic, and `B-1200` added the nightly capture cell. The
full-catalog epic (`B-1181`) is closed.

The count is capture coverage, not capability parity. `VulkanCanvas`, `MetalCanvas`,
tray requests, and the TUI's OS file, color, and font dialogs appear as labeled
degradation frames under contract §8. The lane still has no numbered `MATRIX` cell and
its API remains provisional.

A terminal is a real platform with real conventions: a cell grid, a cursor, keyboard
input, ANSI styling, and a scrollback buffer. It is not a small window. A cell-grid
backend has to answer questions the desktop lanes never face. What is the natural size
of a label when the unit is a character cell rather than a pixel? How does a slider
render when the finest addressable movement is one column? What does a split pane mean
when the gutter is a column of box-drawing characters? Which widget kinds have a
faithful cell representation, and which must degrade to a labeled placeholder that names
the missing capability and the lane, as `B-1192` requires? Those are design decisions,
and `B-1182` is the contract that records them.

The seam makes the attempt legitimate. `Backend` does not require a native window
handle; `NativeHandle` is an associated type, the tray and capture methods already
default to typed refusals, and the dialog surface is a required method the lane must
implement or justify. `TextMeasure` is a trait, so cell metrics can replace
pixel metrics without touching application code. `UiEvent` is normalized above the
backend, so keyboard-driven focus, activation, and text input can arrive as the same
records a desktop lane emits. What the seam cannot do is hide fidelity loss. A terminal
cannot display a photograph, a GPU surface, or an OS file dialog; the backend
must say so with `UnsupportedWidget` or `UnsupportedCapability`, and the gallery must
show the labeled placeholder rather than a fabricated success.

> **Honesty.** The TUI lane remains in development. The crate, runner, capture script,
> and 74 committed 640 x 384 captures exist, but there is no numbered matrix cell and
> several capability cells are labeled degradation frames rather than working native
> controls. A captured cell is evidence that the example mounts and settles, not
> evidence of desktop parity.

## Summary

- The seam does not require a window system. The browser and the terminal are both
  legitimate targets; the browser has a working backend and the terminal has a
  first-cut, in-development one.
- `WebBackend` in `crates/native-gui-web` implements `Backend` and `TextMeasure` for
  `wasm32-unknown-unknown`, creating all 33 `WidgetKind` variants: 30 as semantic
  HTML5 controls or structures, 3 (`FontDialog`, `VulkanCanvas`, `MetalCanvas`) as
  labeled capability placeholders, and system tray requests as fixed viewport DOM notes.
- Browser event delivery is cooperative. `run_web` drains a `VecDeque<UiEvent>` on each
  `requestAnimationFrame`; `wait_event` cannot block, so `run_until_closed` is not the
  browser runner.
- The `AppHost` seam in `native-gui-host` decouples application domain services (local,
  BFF, or MCP tools) from the rendering `Backend`. `run_web_with_host` applies host
  responses as `HostCommand`s on a subsequent turn; the same compiled `.wasm` runs
  standalone or full-stack based on page bootstrap (`HOST-001`).
- The Web lane applies computed bounds as absolute CSS pixels, measures text through a
  hidden DOM span on wasm32 with an intrinsic fallback elsewhere, and supports
  `<dialog>`, file and color inputs, and a 2D `<canvas>`.
- Web evidence is contract tests, a wasm32 compile gate, and a complete 74/74
  screenshot lane at 1280 x 800 — 36 widgets, 20 demos, and 18 applications — with a
  6-bit visual-regression baseline. There is still no `MATRIX` cell. Menus and
  filesystem persistence are not represented; GPU surfaces are labeled placeholders,
  not rendered surfaces.
- The terminal lane is in development with a complete evidence set: `B-1181` is
  closed, `crates/native-gui-tui` provides a first-cut cell-grid `TuiBackend` with
  `snapshot_rgba()` and full-catalog rendering, and `tui_capture` plus the capture
  script produced 74/74 committed 640 x 384 frames through the shared
  `native-gui-showcase` builders. The TUI baseline uses a zero-bit threshold because
  the raster is deterministic; GPU, tray, and OS-dialog cells remain labeled
  degradation frames.

## Try it

1. Run the Web lane's host suite and the wasm32 compile gate:

   ```bash
   cargo test -p native-gui-web
   cargo check --target wasm32-unknown-unknown -p native-gui-web --tests --example web_demo
   ```

2. Open `crates/native-gui-web/src/lib.rs`, find `create_widget`, and follow one of the
   newer kinds (`DataGrid`, `FontDialog`, or `RichText`) into `widgets_remaining.rs`.
   Then list which property setters for that kind still return `UnsupportedWidget`.
   Compare the creation path with the update path; the exercise is to separate "the
   browser cannot" from "this backend has not yet."

3. Read the closed rows `B-1181`, `B-1199`, and `B-1200` in `docs/backlog.md`, then
   check the artifacts they name: the 74 Web and 74 TUI PNGs under
   `docs/screenshots/`, the two baselines under `docs/screenshots/baselines/`, and the
   nightly capture job in `.github/workflows/ci.yml`. The point is the same discipline
   Chapter 22 applies to desktop parity: a row is a plan until the artifact exists,
   and a closed row should still be checkable against the tree.

*Sources:* `crates/native-gui-web/src/lib.rs`, `crates/native-gui-web/Cargo.toml`,
`crates/native-gui-host/src/lib.rs`, `crates/native-gui-host/Cargo.toml`,
`crates/native-gui-web/src/host.rs`, `crates/native-gui-web/web/host.js`,
`crates/native-gui-tui/src/lib.rs`, `crates/native-gui-tui/src/grid.rs`,
`crates/native-gui-tui/src/bin/tui_capture.rs`, `crates/native-gui-tui/Cargo.toml`,
`crates/native-gui-showcase/src/lib.rs`, `crates/native-gui-showcase/Cargo.toml`,
`crates/native-gui-web/tests/web_dom_contracts.rs`,
`crates/native-gui-web/examples/web_demo.rs`, `crates/native-gui-web/web/index.html`,
`scripts/test_web_backend.sh`, `scripts/capture_web_screenshots.sh`,
`scripts/capture_tui_screenshots.sh`, `scripts/visual_regression.py`,
`scripts/update_screenshot_gallery.py`, `docs/screenshots/manifest.json`,
`docs/screenshots/baselines/web.json`, `docs/screenshots/baselines/tui.json`,
`docs/design/wasm-dom-backend.md`,
`docs/decisions/host-001-app-host-service-seam.md`,
`docs/design/tui-and-wasm-screenshot-contract.md`, `docs/screenshot-gallery.md`,
`docs/quality/testing-matrix.md`, `Cargo.toml` (workspace members),
`docs/backlog.md` (`B-1181`…`B-1226`).

**Next:** [Part IV — Quality and Operations](../part-4-quality/00-part-intro.md) →
