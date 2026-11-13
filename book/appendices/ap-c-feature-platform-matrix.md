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
| `cocoa-backend` | Cocoa lane (core shipped) | macOS target gate | Pulls `objc2`, `objc2-foundation`, and `objc2-app-kit`; live Apple Silicon evidence, 73/76 screenshot examples captured (96.1%; B-632, B-645, B-696) |
| `web` / `web-backend` | WebAssembly backend selector | wasm32 target gate | Exposes `backend::web` and aliases `NativeBackend` to `WebBackend` (B-1205) |
| `host` | Application host service bridge (`native-gui-host`) | wasm32 / Web crate | Opt-in on `native-gui-web`; separates domain services (local, BFF, MCP) from the rendering `Backend` (`HOST-001`, B-1207) |
| `vulkan-demo` | Embedded Vulkan cube demo (ash) | Any | Example-level rendering code |
| `property-grid` | PropertyGrid substrate + typed facades | Any | Advanced-controls family (Chapter 28) |
| `styled-text` | StyledText family | Any | Placeholder until the provider spike lands |
| `webview` | WebView family | Any | Placeholder; system-engine hosting plan |
| `advanced-controls` | Aggregate of the three above | Any | Convenience feature |
| `bench` | Criterion benchmark harness (`dep:criterion`) | Any | `cargo bench --features bench`; keeps the C-toolchain dependency off the default example/test graph (B-452) |

**Rules.** The `native-gui` facade selects exactly one native desktop backend per build:
the backend dependencies are target-gated (`gtk-backend` on Linux, `windows-backend` on
Windows, `cocoa-backend` on macOS), and the facade's `NativeBackend` alias resolves to that
one backend. Enabling two desktop selectors in the same facade build (for example
`gtk-backend` + `windows-backend`) is unsupported and does not produce a hybrid backend;
compile the backend crates individually when you need to check more than one on a host.
The WebAssembly backend (`crates/native-gui-web`) targets `wasm32-unknown-unknown`
via `wasm-bindgen` and `web-sys`; on wasm32 the facade also carries an optional,
target-gated `native-gui-web` dependency, but does not re-export `WebBackend`, so a
browser application imports `native_gui_web` directly. Default-features builds must
always compile and pass tests — that is the Mock lane. Application crates mirror the
starter template's feature block (Chapter 3).

## Platform lanes

The canonical cell list is Chapter 24 (`MATRIX-001`…`MATRIX-007`); the table below maps
each lane to the cells that actually exercise it.

| Lane | OS | Evidence cell | Status |
|---|---|---|---|
| Mock | any | `MATRIX-001` (Linux), `MATRIX-004` (Windows), `MATRIX-006` (macOS) | Reference lane; always compiled; semantic oracle; in-memory `wake_handle` unblocks `wait_event` |
| GTK4 | Linux | `MATRIX-002` (X11); `MATRIX-003` (Wayland) is out of scope | Shipping; test matrix + screenshots; `glib::MainContext::wakeup` event-loop wake handle (B-666, B-686) |
| Win32 | Windows | `MATRIX-005` (plus the Windows capture script) | Shipping; test matrix + screenshots; `WM_TASK_WAKE` event-loop wake handle (B-149) |
| Cocoa | macOS | `MATRIX-007` (native; `MATRIX-006` is the macOS Mock cell) | Core shipped and runtime-verified (M1; B-632, B-645); 73/76 screenshot examples captured (96.1%; VulkanCanvas unsupported on macOS, MetalCanvas supported via B-1155); `VulkanCanvas` reports `UnsupportedCapability("vulkan_surface")`; the native `MetalCanvas` surface (`metal_surface`, `CAMetalLayer`) is implemented (B-1155); the `VulkanCanvas`-to-Metal fallback bridge (M17) remains planned |
| Web | WebAssembly / Browsers | `crates/native-gui-web/tests/web_dom_contracts.rs` (contract suite) | Shipping substrate; `wasm32-unknown-unknown` target; all 34 `WidgetKind` variants create an element via `web-sys` (31 HTML controls or structures, with MultiSelect rendering `<select multiple>` per B-1438; `FontDialog`, `VulkanCanvas`, and `MetalCanvas` are labeled placeholders; tray icon requests yield labeled DOM placeholders); cooperative `run_web` event pump via `requestAnimationFrame`; optional `AppHost` service seam (`HOST-001`); gallery 75/76 captured at 1280 x 800 (37 widgets, 20 demos, 18 applications; the multi-select dropdown demo is still in development) with a 6-bit visual-regression baseline; GPU, tray, and font-dialog cells are labeled degradation frames, not parity evidence; no numbered `MATRIX` cell (B-1166..B-1171, B-1181..B-1226) |
| TUI | Terminals | Capture contract (`docs/design/tui-and-wasm-screenshot-contract.md`) | **In development.** `crates/native-gui-tui` provides a first-cut cell-grid `TuiBackend` with `snapshot_rgba()`, `save_png`, and full-catalog rendering; capabilities the lane cannot provide render labeled placeholders. `crates/native-gui-tui/src/bin/tui_capture.rs` and `scripts/capture_tui_screenshots.sh` produced 76/76 committed 640 x 384 captures (37 widgets, 21 demos, 18 applications) through the shared `native-gui-showcase` builders; the TUI baseline uses a zero-bit threshold because the raster is deterministic; GPU, tray, and OS-dialog cells are labeled degradation frames, not parity evidence. The full-catalog epic `B-1181` is closed; the lane still has no numbered `MATRIX` cell (B-1182..B-1200, B-1212..B-1226) |

**Test levels (evidence tiers):** `L0` compile-check · `L1` headless unit ·
`L2` headless functional/walkthroughs · `L3` native smoke · `L4` captured
screenshots. Always name the tier a claim actually reached (Chapter 22).

## Capability families

| Family | Scope | Shared model | Native application | Status | Evidence tier |
|---|---|---|---|---|---|---|
| `CAP-001` | Accessibility metadata (`AccessibilitySpec`, roles/states) | Implemented | Win32 `IAccessible` + `WM_GETOBJECT` shipped; GTK `GtkAccessible` and Cocoa `NSAccessibility` bridges shipped; UIA on the roadmap (`B-374` family) | Done (`B-205`–`B-207`, `B-663`) | `L1`–`L3`: Mock metadata units; Win32 NVDA/Narrator runtime; GTK AT-SPI event probe; Cocoa AppKit contract (`accessibility_attribute_propagation_contract`) |
| `CAP-002` (+`-c`) | Focus/tab order; keyboard & IME contracts | Implemented (`crates/native-gui-core/src/focus.rs`; event contracts) | Native focus per lane; IME per lane | Done for focus/tab order (`B-224`); IME per lane | `L1`–`L3`: Mock focus contracts; Win32 `SetFocus`/`WM_SETFOCUS`; GTK `crates/native-gui/tests/gtk_focus.rs` smoke; Cocoa `acceptsFirstResponder` path |
| `CAP-004` (+`-c`, `-d`) | Theming; system mode detection; stock art | Implemented (tokens, capability queries, art provider) | Native theme application per lane; native art tier per lane | Done for native theme (`B-230`); art tier per lane | `L1`–`L3`: token/theme units; Win32 `set_theme` + `WM_SETTINGCHANGE`; GTK CSS provider + theme observer; Cocoa `NSAppearance` + distributed notification |
| `CAP-005` | Display and monitor metrics (`DisplayInfo`, work areas, scale factors; `DisplayChanged`) | Implemented (`crates/native-gui-core/src/displays.rs`: capability query + typed `display_metrics` error) | Win32 `EnumDisplayMonitors` + `WM_DPICHANGED` → `DisplayChanged`; GTK monitor query and `DisplayChanged`; Cocoa screen query and screen-parameter observer | Done (`B-383`) | `L1`–`L3`: Mock display contracts; per-lane native enumeration and change bridges |
| `CAP-016` / `M15` | Event loop wake handles & thread contract (`UiProxy`, `Backend::wake_handle`, `UiEvent::TasksPending`) | Implemented (`crates/native-gui-core/src/async_ui.rs`, `crates/native-gui-core/src/events.rs`, `B-149`) | Shipped across all backends: Win32 `WM_TASK_WAKE` (`PostThreadMessageW`), GTK4 `glib::MainContext::wakeup`, Cocoa `CFRunLoopWakeUp(CFRunLoopGetMain())`, Mock atomic wake flag | Done (`B-666`) | `L1`–`L3`: Mock atomic-flag wake test; native wake handles exercised on each lane |
| `CAP-025` / `M14` | Window state and geometry (`WindowGeometry`, `WindowShowState`, display clamping; atomic JSON helpers require opt-in `serde`) | Implemented (`crates/native-gui-core/src/window_state.rs`) | Geometry helpers are backend-independent; JSON save/load is explicitly called by applications and is not automatic | Done (shared model; JSON behind opt-in `serde`) | `L1`–`L2`: `window_state` unit and JSON round-trip tests with `serde` |
| `CAP-026` / `M17` | GPU surface degradation & capability discovery (`ui.supports_capability("vulkan_surface")` / `ui.supports_capability("metal_surface")`, `GuiError::UnsupportedCapability`, `StrictFail` / `DiagnosticPlaceholder` / `Canvas2DFallback`) | Implemented baseline (`GpuSurfaceCapabilities`, policy dispatch, deterministic Mock simulation) ([decision](../../docs/decisions/cap-026-gpu-surface-contract.md)) | Win32/GTK4 report existing Vulkan host-surface support (`metal_surface` unavailable); Cocoa reports no Vulkan surface (typed refusal) and implements the native `MetalCanvas` surface (`metal_surface`, `CAMetalLayer`, B-1155); the diagnostic/2D fallback renderers and the `VulkanCanvas`-to-Metal bridge (M17) remain planned | Baseline done; M17 fallback planned | `L1`–`L3`: Mock capability simulation and per-lane capability reports; native MetalCanvas contract (B-1155); Vulkan→Metal bridge not built |
| `HOST-001` | Application host service seam (`AppHost`, `HostCall`, `HostResponse`, `HostCommand`, `HostRunner`) | Implemented (`crates/native-gui-host`, `crates/native-gui-web/src/host.rs`, `crates/native-gui-web/web/host.js`) | Decouples domain operations from the rendering `Backend`; local/mock in-process, or browser-injected BFF / MCP Streamable HTTP adapter (`HOST-001`, B-1207) | Implemented (`HOST-001`) | `L1`–`L2`: in-process host tests; browser adapter compile-check (no automated browser E2E) |
| `LAY-001` / `Tabs` | Dynamic tab height measurement & empty page protection | Implemented (`crates/native-gui-core/src/ui.rs`, `crates/native-gui-core/src/widgets.rs`) | Dynamic DPI/typography natural height resolution via `backend.natural_size(id)` with 30.0pt fallback floor (`MIN_TABS_HEIGHT`) across all lanes | Done (`B-662`) | `L1`–`L3`: Mock layout units; native `natural_size` paths on GTK/Win32/Cocoa |
| `PA-101` (`a`, `f`, …) | Paint program surfaces; close guards | Implemented (surfaces, `set_close_guard` + `CloseRequested`) | Per lane as designed | Implemented (shared contract) | `L1`–`L2`: Mock walkthroughs; `L4` where a lane capture covers the surface |
| `ADV-*` / `PG-*` | Advanced families (gated) | Property model + mutation/validation contract landed (`crates/native-gui-core/src/properties.rs`) | Hosting proven Mock + Win32; GTK pending; engines per manifest | Partial — gated | `L1`–`L2`: Mock + Win32 hosting; GTK not yet proven |

`Status` records each family's state at this snapshot; `Done` names the backlog item(s)
that closed the gap. `Evidence tier` names the strongest tier actually reached on the
`L0`–`L4` scale above; a lane not named in a row has not produced independent evidence
for that family.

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
`crates/native-gui-showcase/src/lib.rs`, `crates/native-gui-web/tests/web_dom_contracts.rs`,
`scripts/capture_tui_screenshots.sh`, `scripts/visual_regression.py`,
`docs/screenshots/baselines/web.json`, `docs/screenshots/baselines/tui.json`,
`docs/screenshot-gallery.md`,
`docs/decisions/cap-025-window-state-persistence-contract.md`,
`docs/decisions/cap-026-gpu-surface-contract.md`, `docs/backlog.md`
(`B-1181`…`B-1226`).

**See also:** Chapter 22 (parity and capabilities), Chapter 24 (the test matrix).
