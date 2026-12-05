# Web (DOM / WebAssembly) Backend

The web backend runs the same widget API in a browser. It compiles to
`wasm32-unknown-unknown`, creates real HTML elements, and lets the browser
draw them. There is no WebView widget here, and no WebGL or WebGPU surface.

The longer architecture note is [WebAssembly / DOM Backend](../design/wasm-dom-backend.md).
This page is the practical guide: how it maps widgets, how to build it, and
what it does not do.

## Requirements

- The `wasm32-unknown-unknown` Rust target.
- `wasm-bindgen` CLI **0.2.129**, matching the crate version pinned in
  `Cargo.lock` (CI installs exactly that version).
- The `web-backend` feature (an alias for `web`) when you depend on
  `native-gui`. The implementation lives in `crates/native-gui-web/`.

Ordinary `cargo run --example` on your desktop does not produce a web app.
Build for `wasm32-unknown-unknown` and serve the bindings, or use the scripts
below.

## Architecture

`WebBackend` implements the shared `Backend` trait. It creates and updates
DOM nodes directly (no virtual DOM). Layout uses the same engine as the
desktop backends, with text measurement taken from the DOM or a canvas.
The event loop is cooperative: `requestAnimationFrame` and DOM listeners
feed `UiEvent`s; the backend does not block the browser thread.

CSS pixels are the logical pixels, and `window.devicePixelRatio` is the
scale. HTML controls are scaled by the browser. For `Canvas`, the backend
sizes the element’s pixel buffer as its CSS size times the device pixel
ratio so the drawing stays sharp. See [High-DPI Displays](high-dpi.md).

### Widget Mapping

All 34 core `WidgetKind` variants are created. A representative mapping:

| `WidgetKind` | HTML |
|---|---|
| `Window`, `Container`, `Tabs`, `SplitPane`, `Toolbar` | `div` (with roles and structure for tabs, panes and tools) |
| `Label` | `span` |
| `Button` | `button` |
| `TextInput` | `input` |
| `TextArea` | `textarea` |
| `Checkbox`, `RadioButton` | `label` wrapping an `input` of the matching type |
| `Slider` | `input type="range"` |
| `ProgressBar` | `progress` |
| `GroupBox` | `fieldset` |
| `Separator` | `hr` |
| `LinkLabel` | `a` |
| `ComboBox`, `MultiSelect`, `DataList` | `select` |
| `ColorDialog` | `input type="color"` |
| `FileChooserDialog` | A file `input`, triggered from a button-styled control |
| `AlertDialog` | `dialog` |
| `Canvas` | `canvas`, drawn with `CanvasRenderingContext2D` |
| `VulkanCanvas`, `MetalCanvas` | A labeled placeholder. The backend does not create a WebGPU or WebGL surface. |

Lists, trees, grids, calendars, date pickers, spin boxes, images, rich text
and font-dialog affordances are built as small HTML composites in
`crates/native-gui-web/src/lib.rs` and `widgets_remaining.rs`. Clipboard
read and write use the Web Clipboard API.

### What It Does Not Do

- It does not host a nested WebView or a browser-inside-the-browser.
- `VulkanCanvas` and `MetalCanvas` are placeholders, not GPU contexts.
- There is no system tray on the web.

## Build, Test and Capture

Typecheck and build the crate for wasm:

```bash
rustup target add wasm32-unknown-unknown
cargo check --target wasm32-unknown-unknown -p native-gui-web
cargo check --target wasm32-unknown-unknown -p native-gui-web --tests
cargo check --target wasm32-unknown-unknown -p native-gui-web --example web_demo
```

`scripts/test_web_backend.sh` runs those checks and, if `wasm-pack` is
installed, the headless browser tests. If `wasm-pack` is missing, the script
still reports that the wasm32 build and host contract tests passed, and tells
you how to install `wasm-pack` for the browser tests.

Crate examples: `web_demo` and `web_host_demo` (the latter needs the `host`
feature). To stage a wasm artifact for local serving,
`scripts/prepare_web_stage.py` builds `native-gui-web` for
`wasm32-unknown-unknown`.

Gallery captures:

```bash
bash scripts/capture_web_screenshots.sh
```

That script needs the wasm32 target, `wasm-bindgen`, and the capture helpers
it documents at the top of the file.

CI typechecks and rustdocs the web crate for `wasm32-unknown-unknown` (see
`.github/workflows/ci.yml`). Screenshot capture for web and TUI is a separate
workflow (`.github/workflows/screenshots.yml`) and is skipped when its
conditions are not met.
