# Appendix C — Feature, Platform, and Capability Matrix

Three matrices in one appendix: what Cargo features select (build-time), what each
lane is (platform), and which capability families exist with their current status.
The repository's live versions are `Cargo.toml`, `docs/quality/testing-matrix.md`, and the
roadmap documents; this appendix is the book's snapshot of the tracked version.

## Cargo features

| Feature | Enables | Gate | Notes |
|---|---|---|---|
| *(default)* | Shared model + Mock backend | Always | `default = ["full"]` — headless Mock backend enabled by default, no native toolkit compiled |
| `widgets-*` | Eight widget-family projections into `WidgetKind`: `text` = {`TextInput`, `TextArea`, `LinkLabel`, `RichText`}; `choice` = {`Checkbox`, `RadioButton`, `ComboBox`}; `range` = {`Slider`, `SpinBox`, `ProgressBar`}; `data` = {`ListView`, `TreeView`, `DataList`, `DataGrid`}; `media` = {`Image`}; `canvas` = {`Canvas`, `VulkanCanvas`, `MetalCanvas`}; `chrome` = {`Tabs`, `SplitPane`, `Toolbar`} plus menus; `pickers` = {`DatePicker`, `Calendar`, `FileChooserDialog`, `ColorDialog`, `FontDialog`}; always-on core = {`Window`, `Container`, `Label`, `Button`, `Separator`, `GroupBox`, `AlertDialog`} | Any | Defines the projection π_F(W) in Chapter 4; `full` includes all eight and the facade forwards each to selected backends. Only `widgets-media` currently applies its `#[cfg]` gate (`Image`, B-1023 family 1); the other seven names are defined but not yet populated, so they do not remove kinds yet. `#[non_exhaustive]` keeps downstream matches semver-safe. |
| `gtk-backend` | GTK4 lane | Linux target gate | Pulls `gtk4`, `gdk4-wayland`, `gdk4-x11` |
| `windows-backend` | Win32 lane | Windows target gate | Pulls `windows` + `windows-core` with the Win32 feature set |
| `cocoa-backend` | Cocoa lane (core shipped) | macOS target gate | Pulls `objc2`, `objc2-foundation`, and `objc2-app-kit`; live Apple Silicon evidence, 73/74 screenshot examples captured (98.6%; B-632, B-645, B-696) |
| `web` / `web-backend` | WebAssembly backend selector | wasm32 target gate | Exposes `backend::web` and aliases `NativeBackend` to `WebBackend` (B-1205) |
| `host` | Application host service bridge (`native-gui-host`) | wasm32 / Web crate | Opt-in on `native-gui-web`; separates domain services (local, BFF, MCP) from the rendering `Backend` (`HOST-001`, B-1207) |
| `vulkan-demo` | Embedded Vulkan cube demo (ash) | Any | Example-level rendering code |
| `property-grid` | PropertyGrid substrate + typed facades | Any | Advanced-controls family (Chapter 28) |
| `styled-text` | StyledText family | Any | Placeholder until the provider spike lands |
| `webview` | WebView family | Any | Placeholder; system-engine hosting plan |
| `advanced-controls` | Aggregate of the three above | Any | Convenience feature |
| `bench` | Criterion benchmark harness (`dep:criterion`) | Any | `cargo bench --features bench`; keeps the C-toolchain dependency off the default example/test graph (B-452) |

**Rules.** Exactly one native desktop backend feature per build (`gtk` + `windows` together
is invalid). The WebAssembly backend (`crates/native-gui-web`) targets `wasm32-unknown-unknown`
via `wasm-bindgen` and `web-sys`; on wasm32 the facade also carries an optional,
target-gated `native-gui-web` dependency, but does not re-export `WebBackend`, so a
browser application imports `native_gui_web` directly. Default-features builds must
always compile and pass tests — that is the Mock lane. Application crates mirror the
starter template's feature block (Chapter 3).

## Platform lanes

| Lane | OS | Evidence cell | Status |
|---|---|---|---|
| Mock | any | `MATRIX-003` | Reference lane; always compiled; semantic oracle; in-memory `wake_handle` unblocks `wait_event` |
| GTK4 | Linux | `MATRIX-001`, `004`, `005` | Shipping; test matrix + screenshots; `glib::MainContext::wakeup` event-loop wake handle (B-666, B-686) |
| Win32 | Windows | `MATRIX-002` (+ capture script) | Shipping; test matrix + screenshots; `WM_NATIVE_GUI_WAKE` event-loop wake handle (B-149) |
| Cocoa | macOS | `MATRIX-006` (Mock), `MATRIX-007` (native) | Core shipped and runtime-verified (M1; B-632, B-645); 73/74 screenshot examples captured (98.6%; VulkanCanvas unsupported on macOS, MetalCanvas supported via B-1155); `VulkanCanvas` reports `UnsupportedCapability("vulkan_surface")`; the native `MetalCanvas` surface (`metal_surface`, `CAMetalLayer`) is implemented (B-1155); the `VulkanCanvas`-to-Metal fallback bridge (M17) remains planned |
| Web | WebAssembly / Browsers | `tests/web_dom_contracts.rs` (contract suite) | Shipping substrate; `wasm32-unknown-unknown` target; all 33 `WidgetKind` variants create an element via `web-sys` (30 real HTML controls or structures; `FontDialog`, `VulkanCanvas`, and `MetalCanvas` are labeled placeholders; tray icon requests yield labeled DOM placeholders); cooperative `run_web` event pump via `requestAnimationFrame`; optional `AppHost` service seam (`HOST-001`); gallery 74/74 captured at 1280 x 800 (36 widgets, 20 demos, 18 applications) with a 6-bit visual-regression baseline; GPU, tray, and font-dialog cells are labeled degradation frames, not parity evidence; no numbered `MATRIX` cell (B-1166..B-1171, B-1181..B-1226) |
| TUI | Terminals | Capture contract (`docs/design/tui-and-wasm-screenshot-contract.md`) | **In development.** `crates/native-gui-tui` provides a first-cut cell-grid `TuiBackend` with `snapshot_rgba()`, `save_png`, and full-catalog rendering; capabilities the lane cannot provide render labeled placeholders. `crates/native-gui-tui/src/bin/tui_capture.rs` and `scripts/capture_tui_screenshots.sh` produced 74/74 committed 640 x 384 captures (36 widgets, 20 demos, 18 applications) through the shared `native-gui-showcase` builders; the TUI baseline uses a zero-bit threshold because the raster is deterministic; GPU, tray, and OS-dialog cells are labeled degradation frames, not parity evidence. The full-catalog epic `B-1181` is closed; the lane still has no numbered `MATRIX` cell (B-1182..B-1200, B-1212..B-1226) |

**Test levels (evidence tiers):** `L0` compile-check · `L1` headless unit ·
`L2` headless functional/walkthroughs · `L3` native smoke · `L4` captured
screenshots. Always name the tier a claim actually reached (Chapter 22).

## Capability families

| Family | Scope | Shared model | Native application |
|---|---|---|---|
| `CAP-001` | Accessibility metadata (`AccessibilitySpec`, roles/states) | Implemented | Win32 `IAccessible` + `WM_GETOBJECT` shipped; GTK/Cocoa bridges shipped (`B-205`…`B-207`, `B-663`); UIA on the roadmap (`B-374` family) |
| `CAP-002` (+`-c`) | Focus/tab order; keyboard & IME contracts | Implemented (`crates/native-gui-core/src/focus.rs`; event contracts) | Native focus per lane (`B-224`); IME per lane |
| `CAP-004` (+`-c`, `-d`) | Theming; system mode detection; stock art | Implemented (tokens, capability queries, art provider) | Native theme application per lane (`B-230`); native art tier per lane |
| `CAP-005` | Display and monitor metrics (`DisplayInfo`, work areas, scale factors; `DisplayChanged`) | Implemented (`crates/native-gui-core/src/displays.rs`: capability query + typed `display_metrics` error) | Win32 enumeration and `WM_DPICHANGED` → `DisplayChanged` shipped; GTK/Cocoa lanes tracked (`B-383`) |
| `CAP-016` / `M15` | Event loop wake handles & thread contract (`UiProxy`, `Backend::wake_handle`, `UiEvent::TasksPending`) | Implemented (`crates/native-gui-core/src/async_ui.rs`, `crates/native-gui-core/src/events.rs`, `B-149`) | Shipped across all backends (B-666): Win32 `WM_NATIVE_GUI_WAKE`, GTK4 `glib::MainContext::wakeup`, Cocoa `CFRunLoopWakeUp(CFRunLoopGetMain())`, Mock atomic wake flag |
| `CAP-025` / `M14` | Window state and geometry (`WindowGeometry`, `WindowShowState`, display clamping; atomic JSON helpers require opt-in `serde`) | Implemented (`crates/native-gui-core/src/window_state.rs`) | Geometry helpers are backend-independent; JSON save/load is explicitly called by applications and is not automatic |
| `CAP-026` / `M17` | GPU surface degradation & capability discovery (`ui.supports_capability("vulkan_surface")` / `ui.supports_capability("metal_surface")`, `GuiError::UnsupportedCapability`, `StrictFail` / `DiagnosticPlaceholder` / `Canvas2DFallback`) | Implemented baseline (`GpuSurfaceCapabilities`, policy dispatch, deterministic Mock simulation) ([decision](../../docs/decisions/cap-026-gpu-surface-contract.md)) | Win32/GTK4 report existing Vulkan host-surface support (`metal_surface` unavailable); Cocoa reports no Vulkan surface (typed refusal) and implements the native `MetalCanvas` surface (`metal_surface`, `CAMetalLayer`, B-1155); the diagnostic/2D fallback renderers and the `VulkanCanvas`-to-Metal bridge (M17) remain planned |
| `HOST-001` | Application host service seam (`AppHost`, `HostCall`, `HostResponse`, `HostCommand`, `HostRunner`) | Implemented (`crates/native-gui-host`, `crates/native-gui-web/src/host.rs`, `web/host.js`) | Decouples domain operations from the rendering `Backend`; local/mock in-process, or browser-injected BFF / MCP Streamable HTTP adapter (`HOST-001`, B-1207) |
| `LAY-001` / `Tabs` | Dynamic tab height measurement & empty page protection | Implemented (`crates/native-gui-core/src/ui.rs`, `crates/native-gui-core/src/widgets.rs`) | Dynamic DPI/typography natural height resolution via `backend.natural_size(id)` with 30.0pt fallback floor (`MIN_TABS_HEIGHT`) across all lanes (B-662) |
| `PA-101` (`a`, `f`, …) | Paint program surfaces; close guards | Implemented (surfaces, `set_close_guard` + `CloseRequested`) | Per lane as designed |
| `ADV-*` / `PG-*` | Advanced families (gated) | Property model + mutation/validation contract landed (`crates/native-gui-core/src/properties.rs`) | Hosting proven Mock + Win32; GTK pending; engines per manifest |

## "Not supported" answers

Four typed answers exist — `UnsupportedWidget`, `UnsupportedCapability`,
`WidgetNotFound`, `Backend` — and silent success is not among them. The meanings,
app-side handling, and review questions live in Chapter 22 ("The taxonomy of 'not
supported'"); the capability *names* travel in the error payloads, which is how you
match on them programmatically.

*Sources:* `Cargo.toml`, `crates/native-gui-core/src/widgets.rs` (`WidgetKind`, `ALL_KINDS`,
`WidgetProperty::applicable_kinds`), `docs/roadmaps/lean-integration-release-plan.md`
(widget-family table), `tools/size-probe/README.md`, `docs/quality/testing-matrix.md`,
`crates/native-gui-core/src/access.rs`, `crates/native-gui-core/src/focus.rs`, `crates/native-gui-core/src/theme.rs`, `crates/native-gui-core/src/artprov.rs`, `crates/native-gui-core/src/async_ui.rs`, `crates/native-gui-core/src/window_state.rs`,
`crates/native-gui-web/src/lib.rs`, `crates/native-gui-web/Cargo.toml`,
`crates/native-gui-tui/src/lib.rs`, `crates/native-gui-tui/src/bin/tui_capture.rs`,
`crates/native-gui-showcase/src/lib.rs`, `tests/web_dom_contracts.rs`,
`scripts/capture_tui_screenshots.sh`, `scripts/visual_regression.py`,
`docs/screenshots/baselines/web.json`, `docs/screenshots/baselines/tui.json`,
`docs/screenshot-gallery.md`,
`docs/decisions/cap-025-window-state-persistence-contract.md`,
`docs/decisions/cap-026-gpu-surface-contract.md`, `docs/backlog.md`
(`B-1181`…`B-1226`).

**See also:** Chapter 22 (parity and capabilities), Chapter 24 (the test matrix).
