# PRD: Native GUI v1.0

## 1. Product overview

### 1.1 Document title and version

- PRD: Native GUI v1.0
- Version: 1.2
- Date: 2026-11-25
- Predecessor: PRD v1.1 (2026-09-07)
- Review: PRD v1.1 defense review (`prd-critical-analysis.md` in internal planning docs, with remediation plan)
- User story IDs continue in feature-level PRDs (`docs/prds/prd-file-manager.md` `GH-020`–`GH-034`, `docs/prds/prd-photo-gallery.md` `GH-036`–`GH-049`, `docs/prds/prd-paint-app.md` `GH-050`–`GH-061`, and `docs/prds/prd-markdown-editor.md` `GH-073`–`GH-080`); stories in this core document cover foundational capabilities `GH-001`–`GH-019`, `GH-035` (WYSIWYG visual designer), and platform/architecture additions `GH-081`–`GH-090`.

### 1.2 Product summary

`native-gui` is a cross-platform native GUI library and application framework for Rust. A developer defines a widget graph once through a backend-agnostic abstraction layer (`WidgetKind`, `WidgetSpec`, `Ui<B: Backend>`, and declarative macros), and the library compiles it down to genuine, platform-authentic controls across six target environments:

1. **Windows**: Authentic Win32 controls via `windows-rs` (`native-gui-win32`), supporting standard Win32 window classes, common controls, HiDPI scaling, shell file drops (`DragAcceptFiles` / `WM_DROPFILES`), and row/CAP-009 drag sessions.
2. **Linux**: Native GTK4 widgets via `gtk4-rs` (`native-gui-gtk`), featuring Wayland/X11 support, native modal dialogs (`GtkColorDialog`, `GtkFontDialog`), and DBusMenu / StatusNotifier tray icons.
3. **macOS**: Authentic AppKit controls via modern `objc2` and `objc2-app-kit` (`native-gui-cocoa`), featuring Tier 1–3 AppKit controls, `CAMetalLayer` hardware rendering, Finder file drops, and VoiceOver accessibility.
4. **Web**: Semantic HTML5 DOM elements via WebAssembly (`wasm32-unknown-unknown`, `native-gui-web`), with DOM event listeners, CSS flex layout, HTML5 2D canvas, and non-blocking `requestAnimationFrame` event dispatch.
5. **Terminal (TUI)**: Headless, deterministic cell-grid interface (`native-gui-tui`), rendering full widget graphs over SSH or terminal emulators using Unicode box drawing, ANSI styles, and async-signal-safe termios restoration.
6. **Mock**: In-process headless test backend (`native-gui-mock`), modeling the complete widget graph, property changes, and event flow for zero-display CI testing.

In addition to core desktop rendering, Native GUI v1.0 includes an application host-service seam (`native-gui-host`) for Model Context Protocol (MCP) agent and service decoupling, an original repository-owned flexbox layout engine with window root caching, a standalone WYSIWYG visual designer app (`apps/native-gui-builder`), fine-grained widget-family feature slicing, in-process end-to-end automation testing (`e2e`), and a 34-widget `WidgetKind` catalog.

## 2. Goals

### 2.1 Business goals

- Establish Native GUI as a reliable native Rust GUI framework across desktop, web, and terminal environments by maintaining verified parity across Windows, Linux, macOS, WebAssembly, and TUI.
- Publish a semver-stable `1.0.0` crate ecosystem on crates.io under the MIT license across the 10 publishable workspace crates (`native-gui-core`, `native-gui`, backend crates, `native-gui-host`, `native-gui-showcase`), while keeping example and designer apps (`apps/native-gui-examples`, `apps/native-gui-builder`) unpublished in the same monorepo.
- Support production application development across diverse domains, demonstrated by 76 `gui_*` native examples (including 72 `mock_*` headless twins) such as File Manager, MarkPad, Drawing Board, Photo Gallery, CSV Workbench, SQLite Explorer, Spreadsheet, and Job Runner.
- Ensure lightweight deployments with compact stripped release binaries (`<= 0.90 MB` baseline for `release-small` under `tools/size-probe`).
- Maintain rigorous engineering hygiene through automated CI matrices (`MATRIX-001`–`MATRIX-007`, levels L0–L4), visual glitch heuristics, and a binding Agent Verification Contract (`docs/guides/agent-verification-contract.md`).

### 2.2 User goals

- Write UI layout and interaction logic once in safe Rust and execute natively on Windows, Linux, macOS, WebAssembly browsers, and terminal emulators without platform-specific application branching.
- Rapidly prototype and construct user interfaces visually using the standalone `native-gui-builder` desktop designer or declaratively via the `ui!` and `menu!` macro DSLs.
- Test widget interactions headlessly in CI without allocating virtual display servers, graphics contexts, or pty sessions.
- Compile ultra-lean binaries by selecting only needed widget families (`widgets-text`, `widgets-choice`, `widgets-range`, `widgets-data`, `widgets-media`, `widgets-canvas`, `widgets-containers`, `widgets-pickers`).
- Build responsive, accessible (WCAG 2.1 AA reading order and screen reader support), internationalized, theme-aware, and hardware-accelerated applications with minimal boilerplate.

### 2.3 Non-goals

- No software-drawn widget imitation or canvas-blob rendering on desktop: Native GUI creates genuine Win32, GTK4, and AppKit controls.
- No heavy webview or Electron shells for desktop applications: core controls are genuinely native (the optional `WebView` family hosts the system browser engine for web content inside a native window; it is off by default behind `webview`).
- No web canvas blobs: `native-gui-web` generates authentic semantic HTML5 DOM nodes (`<button>`, `<input>`, `<dialog>`, etc.) that interact naturally with browser accessibility trees and CSS.
- No cloud-hosted visual designer: `native-gui-builder` is distributed as a standalone local desktop application built on Native GUI itself.
- No non-Rust language bindings in core (e.g. C FFI, Python, JavaScript): Native GUI is engineered natively for the Rust ecosystem.
- No arbitrary per-backend public APIs in application code: every portable capability goes through `Ui<B>`; typed native-handle wrappers such as `VulkanCanvasHandle` and `Ui::window_handle` are the explicit, reviewed exceptions.

## 3. User personas

### 3.1 Key user types

1. **Cross-platform app developer**: Targets Windows, Linux, macOS, Web, and Terminal from one codebase.
2. **Linux desktop developer**: Builds GTK4/GNOME applications with native Wayland behaviors and DBusMenu tray icons.
3. **Windows desktop developer**: Builds Win32 applications using `windows-rs` with HiDPI and OLE drag-and-drop.
4. **macOS desktop developer**: Builds AppKit applications using modern `objc2` with `CAMetalLayer` and VoiceOver.
5. **WebAssembly & Browser app developer**: Deploys lightweight Rust applications to modern browsers via HTML5 DOM.
6. **Terminal & DevOps CLI developer**: Ships rich text-user-interface tools that run headlessly or over SSH via cell-grid TUI.
7. **Interactive desktop app developer**: Binds user actions (`Routes::on`), shortcuts, menus, toolbars, and window lifecycle.
8. **Layout-conscious UI developer**: Composes responsive layouts with auto-wrapping flex containers and root caching.
9. **Data-heavy app developer**: Manages large tabular data in `DataGrid` and `DataList` using $O(|\Delta|)$ row deltas.
10. **Workflow-focused desktop developer**: Coordinates native file dialogs, severity alerts, and color/font pickers.
11. **Security & Concurrency-conscious developer**: Enforces safe FFI, isolated worker panic recovery, and zero telemetry.
12. **Visual designer user**: Designs and edits user interfaces visually using the `native-gui-builder` desktop app.
13. **Graphics & High-performance developer**: Hosts Vulkan and Apple Metal viewports with `raw-window-handle` 0.6 interop.
14. **Lean & Resource-constrained developer**: Leverages widget-family feature slicing to ship sub-megabyte binaries.
15. **Test Automation & QA engineer**: Writes deterministic in-process E2E tests and runs automated visual glitch linters.
16. **Application Architect / Service Seam integrator**: Decouples UI from business logic and AI agents via `native-gui-host` and MCP.
17. **Internationalization & Localization specialist**: Manages multi-language translations and locale-aware number/date formatting.
18. **Accessibility-first developer**: Validates 2D spatial focus navigation, assistive labels, and screen reader announcements.
19. **System integrator & Theming designer**: Configures light/dark mode, custom theme palettes, and window geometry persistence.
20. **Library maintainer & Contributor**: Enforces 1:1 twin example coverage, parity gates, and verification contracts.

### 3.2 Role-based access and packaging

- **Core Library Consumer (`native-gui`)**: Uses the unified facade crate with default `full` features (all core modules, 8 widget families, and `mock`) or selects modular features and a target backend (`windows-backend`, `gtk-backend`, `cocoa-backend`, `web-backend`, `tui-backend`).
- **Backend Implementor / Contributor**: Implements or extends the `Backend` trait in workspace crates (`native-gui-gtk`, `native-gui-win32`, `native-gui-cocoa`, `native-gui-web`, `native-gui-tui`, `native-gui-mock`).
- **Host Service Integrator**: Utilizes `native-gui-host` to connect applications with local JSON-RPC services or remote MCP agent streams.
- **Designer / Non-coder**: Uses the compiled `native-gui-builder` executable to produce versioned design JSON documents.

## 4. Functional requirements

### 4.1 Shared widget model (Priority: P0)

The core widget model in `crates/native-gui-core/src/widgets.rs` defines **34 distinct `WidgetKind` variants** in declaration order (`ALL_KINDS`):

- **Text widgets** (`widgets-text`): `Label`, `LinkLabel`, `TextInput`, `TextArea`, `RichText` (styled text runs with formatting and inline links).
- **Choice widgets** (`widgets-choice`): `Button`, `Checkbox`, `RadioButton` (with container-scoped mutual exclusion), `ComboBox`, `MultiSelect` (multi-selection list and searchable popup dropdown).
- **Range widgets** (`widgets-range`): `Slider`, `SpinBox`, `ProgressBar` (determinate and indeterminate).
- **Data widgets** (`widgets-data`): `ListView` (columned headers), `TreeView` (hierarchical nodes), `DataList`, `DataGrid` (multi-column tables with sortable headers and cell selection).
- **Media widgets** (`widgets-media`): `Image` (asset and memory buffer rendering).
- **Canvas & Graphics** (`widgets-canvas`): `Canvas` (portable 2D immediate/retained drawing), `VulkanCanvas` (platform-native Vulkan host handle), `MetalCanvas` (`CAMetalLayer` surface for Apple Metal).
- **Containers** (`widgets-containers`): `Window`, `Container` (vertical/horizontal flex, auto-wrapping), `Separator`, `GroupBox` (titled frame), `Tabs`, `SplitPane` (interactive draggable divider with `SplitPaneMoved` events), `Toolbar` (stable tool IDs, checkable/radio tools, dropdowns).
- **Pickers & Dialogs** (`widgets-pickers`): `DatePicker`, `Calendar` (portable month grid), `FileChooserDialog`, `AlertDialog` (info/warning/error severity), `ColorDialog` (portable color picker), `FontDialog` (portable font picker).

Beyond those 34 `WidgetKind` variants, `native-gui-core` also provides:

- **Advanced Control Substrates** (`advanced.rs` / `properties.rs`, behind `property-grid`, `styled-text`, `webview`, `advanced-controls`): `AdvancedFamily` host extension traits, the `PropertyGrid` typed model/transactional substrate, a `PropertyGrid` inspector (`property_grid.rs`) composed from native editor widgets, a `StyledText` editor (`styled_text.rs`) that pairs a native `RichText` control with a shared document model, and a `WebView` (`webview.rs`) on the platform browser engine.
- **System Integrations**: `TrayIcon` application service (`tray.rs`, `TrayIconSpec` for Windows notification area / FreeDesktop StatusNotifierItem / AppKit `NSStatusItem`) and `StockIcon` / `IconRole` (`artprov.rs` platform stock art provider).

### 4.2 Multi-backend engine support (Priority: P0)

The abstraction layer supports six first-party backends:

- **MockBackend (`native-gui-mock`)**: Headless, zero-dependency engine modeling tree mutations, property sets, layout bounds, and injected events for deterministic CI test suites.
- **GtkBackend (`native-gui-gtk`)**: Genuine Linux GTK4 controls with Wayland/X11 compatibility, native `GtkColorDialog`/`GtkFontDialog`, DBusMenu tray items, and $O(|\Delta|)$ row patching.
- **Win32Backend (`native-gui-win32`)**: Genuine Windows Win32 controls via `windows-rs`, HiDPI monitor scaling, menu bar geometry compensation, `WM_DROPFILES` shell file drops, subclassed row/CAP-009 drag sessions, and notification area tray icons.
- **CocoaBackend (`native-gui-cocoa`)**: Genuine macOS AppKit controls built on modern `objc2` (0.6.4), `objc2-foundation`, and `objc2-app-kit`, featuring `CAMetalLayer` Metal viewports, Finder file drop targets, and VoiceOver accessibility.
- **WebBackend (`native-gui-web`)**: Genuine semantic HTML5 DOM controls for `wasm32-unknown-unknown`, non-blocking `requestAnimationFrame` event dispatch, CSS flex layout, and HTML5 2D canvas.
- **TuiBackend (`native-gui-tui`)**: Headless, deterministic cell-grid terminal engine, rendering all 34 `WidgetKind` variants via box-drawing glyphs, ANSI styling, 16-color block selectors, typographic toggles, and async-signal-safe termios restoration.

### 4.3 Application host service seam & MCP integration (Priority: P1)

- The `native-gui-host` crate provides `AppHost`, `HostCall`, `HostResponse`, `HostCommand`, and `HostRunner` to cleanly decouple backend business logic and AI agents from the UI rendering layer.
- Implements a backend-agnostic `AppHost` service seam (`LocalHost`, `MockHost`, `HostQueue`, `HostRunner`) that pairs with `crates/native-gui-web/web/host.js` (page-local and MCP Streamable-HTTP/SSE browser adapters) and `tools/mcp` (stdio JSON-RPC 2.0 server).
- Host execution results apply on subsequent UI runner ticks without polluting raw `UiEvent` channels.

### 4.4 Owned layout engine & flow containers (Priority: P0, M20)

- The repository-owned flexbox layout engine (`crates/native-gui-core/src/layout/`) calculates natural measurements via `TextMeasure` without external solver dependencies.
- Window root layout caching short-circuits repeated layout passes when trees remain unchanged, so a repeat pass costs a cache lookup instead of a full solve.
- Auto-wrapping flex layout (`ContainerWrap::Wrap` via `Ui::set_container_wrap`) allows tags, chips, cards, and responsive button rows to wrap naturally across container bounds.
- Linear $O(N)$ subtree detachment eliminates quadratic teardown overhead during dynamic widget tree recreation.

### 4.5 Widget-family feature slicing (Priority: P1)

- Fine-grained Cargo features allow compiling out unneeded widget families: `widgets-text`, `widgets-choice`, `widgets-range`, `widgets-data`, `widgets-media`, `widgets-canvas`, `widgets-containers`, `widgets-pickers`.
- Unreached widget variants and backend match arms are excluded by the compiler, keeping `release-small` stripped binaries at or below `0.90 MB` (`0.85 MB` Win32/Cocoa, `0.90 MB` Linux GTK4 baselines in `tools/size-probe`).
- Invocations of compiled-out widget variants return typed `GuiError::UnsupportedWidget` errors.

### 4.6 Events, action routing, and callbacks (Priority: P0)

- `UiEvent` enumeration covers all user interactions: clicks, text changes, selections, file dialog responses, color/font choices, drag-and-drop notifications, window lifecycle, and split-pane movements.
- Action routing with `Routes::on(id, msg)` fires exclusively for verified user actions (`UiEvent::is_action()`), eliminating spurious activations from focus transitions or text input echoes. `Routes::on_any` remains available for low-level event tapping.
- Callback registration supports window close, window resize, and timer ticks by `WidgetId`.

### 4.7 Native dialogs and portable pickers (Priority: P0)

- `FileChooserDialog` and `FileDialog` builders (`open`, `open_multiple`, `save`, `pick_folder`) open OS-native dialogs asynchronously, returning `UiEvent::FileDialogResponse`.
- `AlertDialog` presents native system message boxes styled by severity: `AlertLevel::Info`, `AlertLevel::Warning`, and `AlertLevel::Error`.
- `ColorDialog` and `FontDialog` open native dialogs on GTK4 (`gtk::ColorDialog`, `gtk::FontDialog`) and desktop backends, with ANSI block grids and typographic attribute selectors in TUI.

### 4.8 Data widgets, incremental row deltas, and clipboard (Priority: P0)

- `DataGrid`, `DataList`, `ListView`, and `TreeView` display tabular and hierarchical information with custom column widths and multi-column headers.
- Keyed collection updates (`RowSet`/`RowKey`) compute `RowDelta` diffs, executing $O(|\Delta|)$ insertions, updates, removals, and moves in-place on native controls without table recreation.
- `Ui::copy_to_clipboard` and `Ui::paste_from_clipboard` exchange formatted text, TSV data, and paths via OS clipboards across Win32, GTK4, Cocoa, Web, and Mock.

### 4.9 Menus, toolbars, and keyboard shortcuts (Priority: P0)

- Native menu bars, submenus, context popup menus, and system tray menus bind selection callbacks and accelerator shortcuts (`Ctrl`, `Shift`, `Alt` with letters, numbers, and function keys).
- Portable `Toolbar` coordinates action buttons, separators, toggle tools, and dropdown items.
- In-window menu bars adjust window client area dimensions dynamically to eliminate client area theft.

### 4.10 Graphics, Vulkan, Apple Metal, and Raw Window Handle (Priority: P1)

- `VulkanCanvas` exposes backend-native surface handles on Windows and Linux (Win32 HWND/HINSTANCE, Wayland/X11 display surfaces; Cocoa returns `UnsupportedCapability("vulkan_surface")`).
- `MetalCanvas` binds native `CAMetalLayer` surfaces on macOS for Apple Silicon GPU acceleration.
- Pre-flight capability discovery (`Ui::supports_capability`) and typed degradation policies (`StrictFail`, `DiagnosticPlaceholder`, `Canvas2DFallback`) gracefully manage environments without GPU acceleration.
- The `raw-window-handle` feature implements `raw-window-handle` 0.6 `HasWindowHandle` and `HasDisplayHandle` on `Ui::window_handle`, enabling direct interop with `wgpu`, `softbuffer`, and Vulkan crates.

### 4.11 Declarative DSL, observable state, and JSON round-trip (Priority: P1)

- The `ui!` statement macro builds expressive, tree-structured widget hierarchies with concise per-node property attributes.
- The `menu!` macro constructs deeply nested menu bars with shortcut bindings and icons.
- Observable state container (`Signal`) and `Bindings` propagate reactive data changes to widget properties.
- Design documents round-trip losslessly to and from versioned JSON format.

### 4.12 Standalone WYSIWYG visual designer (Priority: P1, M16)

- The standalone desktop application in `apps/native-gui-builder` runs across Windows, Linux, and macOS.
- Features a drag-and-drop design canvas, component palette, property inspector, tree navigator, live preview pipeline with layout convergence, and JSON import/export.
- Optional `tls` feature (`ureq/tls`) enables `https://` endpoints for the local AI assistant panel (`ai_chat.rs`).

### 4.13 Theming, system theme, and stock art provider (Priority: P1)

- The `Theme` system defines platform-adaptive color palettes, typography, and spacing tokens, supporting live light/dark mode switching and `UiEvent::ThemeChanged` notifications.
- Per-widget styling overrides allow customizing background and foreground colors across supported controls.
- The stock art provider (`artprov.rs`) resolves context-appropriate icons (`StockIcon`, `IconRole`) across Win32 shell icons, GTK icon themes, and macOS SF Symbols.

### 4.14 Concurrency, async task bridge, and panic isolation (Priority: P1)

- The async task bridge (`UiProxy`, `TaskToken`, `async_ui.rs`) schedules background tasks and safely marshals results to the UI thread via bounded FIFO command queues.
- Background worker execution is isolated with `std::panic::catch_unwind`, ensuring panicked worker closures do not strand UI state or leak handles, emitting clean `UiEvent::Task(TaskEvent::Failed)` notifications.
- `TaskToken::sleep_or_cancelled` provides cooperative interruptible sleeps with 25 ms polling quanta, preventing CPU spinning during long background operations.

### 4.15 Accessibility and WCAG compliance (Priority: P1, M7)

- `Ui::spatial_focus_order` traverses focusable widgets in 2D spatial reading order across wrapping flex containers (`ContainerWrap::Wrap`), satisfying WCAG 2.1 reading order criteria.
- `Ui::set_accessible_name` and `Ui::set_accessible_description` instrument interactive widgets with semantic metadata.
- Native accessibility bridges connect to Linux AT-SPI, Windows UI Automation, and macOS `NSAccessibility` (VoiceOver).

### 4.16 Localization and internationalization (Priority: P1, M6)

- Text widgets bind translation keys resolved through `Localizer` fallback chains.
- Number, currency, and date widgets format values using platform locale conventions.
- Runtime locale switches refresh visible widget text dynamically without restarting the application process.

### 4.17 Native drag-and-drop sessions (Priority: P1, CAP-009, M13)

- Comprehensive drag-and-drop session lifecycle: `DragSessionId`, `DragEntered`, `DragMoved`, `DragExited`, `FilesDropped`, `DragCancelled`.
- Handles custom MIME payloads, plain text transfers, and OS-native file manager drops across Windows Win32 (`DragAcceptFiles` / `WM_DROPFILES` and subclassed drag tracking), Linux GTK4 (`GdkDropTarget`), and macOS AppKit (`NSDraggingDestination`).

### 4.18 In-process E2E test automation and visual linters (Priority: P1, M19)

- Opt-in `--features e2e` exposes in-process `Driver`, `Locator`, and `Element` automation APIs across Mock, GTK4, Win32, Cocoa, and TUI.
- Deterministic event simulation triggers clicks, text entry, and keyboard actions with bounded waits.
- Automated visual glitch heuristics linter (`scripts/audit_visual_glitches.py`) verifies screenshot captures for contrast inversions, crushed bounds, and unpainted layout gutters.
- Multi-lane screenshot baselines verify visual regression safety across Windows, Linux, macOS, Web, and TUI.

### 4.19 Polish APIs (Priority: P2)

- DPI scaling and display metrics query connected displays via `displays.rs`.
- Window state persistence (`window_state.rs`) saves and restores window geometry, placement, and maximized state across sessions with multi-monitor clamping (`clamp_to_displays`).
- Tooltip text, cursor styles, and system tray notifications provide native desktop polish.

## 5. User experience

### 5.1 Entry points & first-time developer flow

- Add Native GUI to any Cargo project: `cargo add native-gui`. Default features (`default = ["full"]`) enable the core modules, all 8 widget families, and the headless `mock` backend; no native OS backend is enabled by default, so desktop builds select a backend feature such as `windows-backend`, `gtk-backend`, or `cocoa-backend`.
- For lean applications, disable default features and pick desired families: `native-gui = { version = "1.0", default-features = false, features = ["widgets-text", "widgets-containers", "windows-backend"] }`.
- Follow `docs/guides/tutorial.md` to construct a complete desktop window in minutes.
- Explore 76 `gui_*` native examples (including 72 `mock_*` headless twins) in `apps/native-gui-examples/examples/`.

### 5.2 Core authoring experience

- **Imperative**: Construct a `Ui`, create windows and containers, attach widgets, configure properties via `set_*` accessors, and poll `UiEvent`.
- **Declarative**: Write nested `ui!` macro blocks with reactive `Signal` state bindings and `Routes::on` action handlers.
- **Visual**: Launch `native-gui-builder`, drag controls visually onto the canvas, inspect properties with live preview, and save/load versioned `.native-gui-design.json` documents (or run validated checkout-local export).

### 5.3 Advanced features & edge cases

- Deterministic error taxonomy: unreached widgets return `GuiError::UnsupportedWidget`, unsupported capabilities return `GuiError::UnsupportedCapability`, missing IDs return `GuiError::WidgetNotFound`, and OS allocation failures return `GuiError::ResourceExhausted`.
- Headless Mock fallback: applications running in headless environments log a one-line fallback notice without panicking.
- Canvas degradation: environments lacking hardware Vulkan or Metal renderers degrade gracefully to diagnostic placeholders or 2D canvas surfaces.

### 5.4 UI/UX highlights

- Genuine platform HIG fidelity: macOS traffic lights and SF Symbols, Windows caption controls and flat borders, Linux GTK Adwaita curves and header bars.
- 5-platform visual screenshot gallery (`docs/screenshot-gallery.md`) validates layouts across Windows, Linux, macOS, Web, and TUI.

## 6. Narrative

A software engineer chooses Native GUI for a cross-platform systems monitoring tool. She defines one declarative layout with a toolbar, a split-pane container, a live process table, and a metric graph. She runs `cargo test` in CI where the headless Mock backend validates every button click, sort order, and keyboard shortcut without needing a virtual display server.

When her team packages the app, Linux users get a crisp GTK4 Wayland app with native dark mode; Windows users get a fast Win32 app with HiDPI scaling and `WM_DROPFILES`/row drag-and-drop; macOS users get a polished AppKit application with VoiceOver and Apple Metal charts. Her cloud team runs the exact same code in browser dashboards via WebAssembly, and remote operators manage jobs over SSH via the cell-grid TUI. When a junior developer joins, he adjusts the layout visually in `native-gui-builder` and saves the updated JSON without touching unsafe code. One shared Rust codebase reaches five computing surfaces with zero compromise in native fidelity.

## 7. Success metrics

### 7.1 User-centric metrics

- Time from `cargo add native-gui` to a functioning native window under five minutes on Windows, Linux, and macOS.
- All 34 `WidgetKind` variants available with documented parity across all supported backend lanes.
- 100% of `gui_widget_*` examples maintain 1:1 `mock_widget_*` headless twins verified by `scripts/check_example_coverage.py`.

### 7.2 Business metrics

- Stable `1.0.0` release published across all 10 publishable crates on crates.io with semver-safe public APIs.
- Production adoption across real-world tools tracked in `ADOPTERS.md`.
- Stripped release binary footprint `<= 0.90 MB` with size-optimized profiles (`release-small`).

### 7.3 Technical metrics

- CI green across the full platform matrix (`MATRIX-001`–`MATRIX-007`, levels L0–L4).
- 27/27 hygiene checkers passing cleanly via `python scripts/check_all.py`.
- Window root layout caching, and the sub-100 µs mutation / sub-1 ms `poll_event` budgets enforced by `scripts/benchmarks/check_bench_budgets.sh`.
- In-process E2E automation and visual glitch heuristics linters prevent layout collapse and contrast inversions.
- Strict adherence to the Agent Verification Contract (`docs/guides/agent-verification-contract.md`).

### 7.4 Release criteria for v1.0

- Every P0 story in section 10 is closed with its acceptance criteria verified in CI.
- The public API freezes at `1.0.0`: breaking changes require a `2.0.0` major release, and deprecated APIs carry deprecation notices before removal.
- All public items have clean `rustdoc` coverage (`RUSTDOCFLAGS="-D warnings"`) and guide snippets compile under `guide_doctests`.
- `scripts/check_all.py` (27/27) and `scripts/check_claims.py` pass without discrepancies between public claims and `docs/quality/testing-matrix.md`.
- `ADOPTERS.md` and `docs/quality/release-checklist.md` / the internal `go-live-plan` doc release gates are satisfied before crates.io publication.

## 8. Technical considerations

### 8.1 Monorepo workspace architecture

- `crates/native-gui-core`: Backend-agnostic abstraction, widget model, layout engine, events, and traits.
- `crates/native-gui`: Public facade crate exposing the prelude, declarative macros, and feature re-exports.
- `crates/native-gui-mock`: In-process headless mock backend.
- `crates/native-gui-gtk`: Linux GTK4 backend via `gtk4-rs`.
- `crates/native-gui-win32`: Windows Win32 backend via `windows-rs`.
- `crates/native-gui-cocoa`: macOS AppKit backend via modern `objc2` crates.
- `crates/native-gui-web`: WebAssembly HTML5 DOM backend for `wasm32-unknown-unknown`.
- `crates/native-gui-tui`: Headless cell-grid terminal backend.
- `crates/native-gui-host`: Host service seam and Model Context Protocol (MCP) host transport.
- `crates/native-gui-showcase`: Interactive widget showcase scenes.
- `apps/native-gui-builder`: Standalone WYSIWYG visual designer desktop application (`publish = false`).
- `apps/native-gui-examples`: Canonical example applications and headless twin test suites (`publish = false`).
- `tools/mcp`: Developer tooling and verification MCP servers (`publish = false`).
- `tools/size-probe`: Binary footprint measurement tool (`publish = false`).

### 8.2 Security, memory safety, and privacy

- All unsafe FFI interaction is encapsulated inside backend crates (and `window_handle.rs`) with adjacent `// SAFETY:` comments verified by `scripts/check_safety_comments.py`.
- Background worker panics are isolated via `std::panic::catch_unwind`, preventing strandings or leaks.
- Zero network telemetry, zero background analytics, and zero persistent user logging in core.
- Ephemeral clipboard memory passing directly through operating system APIs.

### 8.3 Scalability & performance

- Rendering and event handling must not block the UI thread; the async bridge marshals background results onto the UI thread.
- Individual widget graph mutations complete under the **`100 µs`** budget on Mock with 10,000 nodes (enforced by `scripts/benchmarks/check_bench_budgets.sh`).
- Layout computation on an unchanged tree is served from the root layout cache (`layout_computation/flat_10k_cached_pass`).
- Event dispatch (`poll_event`) completes under the **`1 ms`** budget (enforced by `scripts/benchmarks/check_bench_budgets.sh`).
- Subtree detachment scales linearly $O(N)$ with zero quadratic overhead.

## 9. Milestones & sequencing

| Milestone | Theme | Description | Status |
|---|---|---|---|
| M1 | macOS backend parity | Modern `objc2` Cocoa backend, AppKit Tier 1–3 parity, Metal layer | Shipped |
| M2–M3 | Theming & System theme | Theme primitives, light/dark detection, runtime switching, per-widget styling | Shipped |
| M4 | Async bridge | Bounded `UiProxy` command channel, worker panic isolation, interruptible sleeps | Shipped |
| M5 | State & Data binding | Observable `Signal` store and `Bindings` reactive properties | Shipped |
| M6 | Localization | Locale chains, translation catalogs, number/date formatting | Shipped |
| M7 | Accessibility | 2D spatial focus navigation (`spatial_focus_order`), AT-SPI, UI Automation, VoiceOver | Shipped |
| M8 | Declarative macro | Ergonomic `ui!` and `menu!` macro DSLs | Shipped |
| M9 | GUI builder round-trip | Versioned JSON design serialization and live preview pipeline | Shipped |
| M10 | Visual regression tests | Screenshot manifest, golden-image baselines, visual glitch linters | Shipped |
| M11 | DPI & Polish APIs | HiDPI scale factor, stock art provider (`StockIcon`), tooltips, cursor styles | Shipped |
| M12 | Motion system | Motion primitives (`motion.rs`), animation timing callbacks, and virtual clock timers | Core Landed / In Progress |
| M13 | Drag and drop | CAP-009 drag sessions, custom MIME payloads, OS file manager drops | Shipped |
| M14 | Window state persistence | Window geometry persistence (`window_state.rs`) and multi-monitor clamping | Shipped |
| M15 | Threading contract hardening | Thread-bound `Ui` (`!Send`/`!Sync`), sendable `UiProxy`, Send/Sync policies | Shipped |
| M16 | WYSIWYG visual designer | Standalone `apps/native-gui-builder` desktop app with palette, canvas, inspector, preview | Shipped (v1) |
| M17 | Embedded GPU & Metal bridge | `MetalCanvas`, `VulkanCanvas`, CAP-026 degradation contracts | Shipped |
| M18 | Competitive task benchmarks | Real task/KPI benchmarks against egui, Slint, iced, Tauri (`BENCH-001`) | In Progress |
| M19 | Native end-to-end automation | In-process test driver, locators, semantic actions, multi-platform runner (`e2e`) | Shipped (Core & Adapters) |
| M20 | Owned layout engine | Original flexbox layout engine, root layout caching, auto-wrapping | Shipped |

## 10. User stories

### Story map summary

| Story | Milestone | Priority | Status |
|---|---|---|---|
| GH-001 Shared widget model | Foundation | P0 | Shipped |
| GH-002 Headless mock backend | Foundation | P0 | Shipped |
| GH-003 GTK4 backend | Foundation | P0 | Shipped |
| GH-004 Win32 backend | Foundation | P0 | Shipped |
| GH-005 macOS Cocoa backend | M1 | P0 | Shipped |
| GH-006 Events and callbacks | Foundation | P0 | Shipped |
| GH-007 Native dialogs | Foundation | P0 | Shipped |
| GH-008 Data widgets and clipboard | Foundation | P0 | Shipped |
| GH-009 Containers and layout | Foundation | P0 | Shipped |
| GH-010 Menus and shortcuts | Foundation | P0 | Shipped |
| GH-011 Vulkan and graphics canvas | Foundation, M17 | P0 | Shipped |
| GH-012 Declarative and state binding | M5, M8, M9 | P1 | Shipped |
| GH-013 Theming and system theme | M2, M3 | P1 | Shipped |
| GH-014 Accessibility | M7 | P1 | Shipped |
| GH-015 Localization | M6 | P1 | Shipped |
| GH-016 Async bridge & panic isolation | M4, M15 | P1 | Shipped |
| GH-017 Memory safety and privacy | Foundation | P0 | Shipped (CI-gated) |
| GH-018 Docs, examples, parity gates | Foundation, M10 | P0 | Shipped (CI-gated) |
| GH-019 Polish APIs and window state | M11, M14 | P2 | Shipped |
| GH-035 WYSIWYG visual designer | M16 | P1 | Shipped (v1) |
| GH-081 WebAssembly HTML5 DOM backend | Architecture | P1 | Shipped |
| GH-082 Headless Cell-Grid TUI backend | Architecture | P1 | Shipped |
| GH-083 Application host seam & MCP | Architecture | P1 | Shipped |
| GH-084 Modern objc2 Cocoa & Metal | M1, M17 | P0 | Shipped |
| GH-085 Widget-family feature slicing | Architecture | P1 | Shipped |
| GH-086 Owned layout engine & wrapping | M20 | P0 | Shipped |
| GH-087 Native drag-and-drop sessions | M13, CAP-009 | P1 | Shipped |
| GH-088 In-process E2E & visual linters | M19, M10 | P1 | Shipped |
| GH-089 Advanced substrates & system tray | Architecture | P2 | Shipped (Core/Tray) |
| GH-090 Raw Window Handle 0.6 interop | Architecture | P1 | Shipped |

---

### 10.1. Define widgets once and render natively everywhere

- **ID**: GH-001
- **Description**: As a cross-platform app developer, I want to define UI widgets once through a shared API and render them natively on Windows, Linux, macOS, WebAssembly, and Terminal environments, so I can maintain one clean codebase.
- **Acceptance criteria**:
  - I can construct a `Ui` instance with any supported platform backend (`MockBackend`, `Win32Backend`, `GtkBackend`, `CocoaBackend`, `WebBackend`, `TuiBackend`).
  - I can create and compose all 34 `WidgetKind` variants through one unified API.
  - The same widget graph compiles and runs across desktop targets, modern web browsers, and terminal sessions without per-platform application branching.
  - Metadata enums (`WidgetKind`, `ContainerDirection`, `AlertLevel`, `Color`) serialize and deserialize cleanly with serde JSON serialization (`--features serde`).

### 10.2. Test widget graphs headlessly with the mock backend

- **ID**: GH-002
- **Description**: As a library maintainer, I want a headless Mock backend that models the complete widget graph, so unit, functional, and scenario tests run deterministically in CI without a display server.
- **Acceptance criteria**:
  - `MockBackend::default()` constructs with no GUI display dependency or extra backend feature flag.
  - `Ui::new`, `create`, `attach`, and `show` succeed and are observable via `widget_count()`, `widget(...)`, and `backend().shown`.
  - `set_*` updates are reflected in the mocked widget metadata immediately.
  - Injected mock events (`inject_click`, `inject_text_change`, `inject_split_pane_moved`) trigger bound callbacks reliably.

### 10.3. Render native GTK4 controls on Linux

- **ID**: GH-003
- **Description**: As a Linux developer, I want a GTK4 backend so my application uses authentic GTK widgets, Wayland behaviors, and GNOME integration.
- **Acceptance criteria**:
  - Building with `--features gtk-backend` enables the GTK4 backend (`native-gui-gtk`) on Linux.
  - All core controls (`Window`, `Label`, `Button`, `TextInput`, `TextArea`, `Checkbox`, `ComboBox`, `ProgressBar`, `VulkanCanvas`) render as genuine GTK4 widgets.
  - Native `GtkColorDialog` and `GtkFontDialog` provide modal picker dialogs dispatching `UiEvent::ColorSelected` and `UiEvent::FontSelected`.
  - System tray icons integrate with FreeDesktop notification areas via DBusMenu / StatusNotifierItem protocols.
  - Incremental collection updates apply in-place via $O(|\Delta|)$ row deltas on `GtkListBox` and data grid models without whole-table recreation.

### 10.4. Render native Win32 controls on Windows

- **ID**: GH-004
- **Description**: As a Windows developer, I want a high-performance Win32 backend using `windows-rs` so my app renders genuine Win32 controls with native message handling and HiDPI responsiveness.
- **Acceptance criteria**:
  - Building with `--features windows-backend` enables the Win32 backend (`native-gui-win32`) on Windows.
  - Standard Win32 control classes (`STATIC`, `BUTTON`, `EDIT`, `SysListView32`, `SysTreeView32`, `msctls_trackbar32`, `msctls_progress32`) instantiate directly from shared widget definitions.
  - In-window menu bars adjust client area geometry dynamically via `AdjustWindowRectEx` preventing menu bar client area theft.
  - Win32 `WM_DROPFILES` / `DragAcceptFiles` file drops and subclassed row/CAP-009 drag sessions handle drops cleanly.
  - System notification area icons render stock 32-bit ARGB pixmaps with native context menus.

### 10.5. Ship macOS Cocoa backend parity with modern objc2

- **ID**: GH-005
- **Description**: As a macOS developer, I want a Cocoa backend built on AppKit using modern `objc2` bindings so the same widget graph renders authentic macOS controls with full Tier 1–3 parity.
- **Acceptance criteria**:
  - Building with `--features cocoa-backend` on macOS compiles using modern `objc2`, `objc2-foundation`, and `objc2-app-kit` crates without legacy `cocoa`/`objc` dependencies.
  - `NSWindow`, `NSButton`, `NSTextField`, `NSTextView`, `NSTableView`, `NSOutlineView`, `NSBox`, and `NSSplitView` provide authentic AppKit presentation.
  - `NSOpenPanel`, `NSAlert`, and `NSPasteboard` implement file chooser, alert, and clipboard behaviors.
  - `UiEvent` polling dispatches through the native `NSApplication` run loop.
  - Supported canonical examples run on macOS with verified screenshot captures.

### 10.6. Handle events and action routing through one unified API

- **ID**: GH-006
- **Description**: As an interactive app developer, I want a shared event and callback API so user interactions, window lifecycle, and action routing work without platform-specific event loops.
- **Acceptance criteria**:
  - I can poll and dispatch `UiEvent` values through `Ui::poll_event` and `Ui::dispatch_events_with`.
  - Action routing with `Routes::on(id, msg)` fires exclusively for true user actions (`UiEvent::is_action()`), preventing spurious events from focus or text-edit notifications.
  - I can register window close and resize callbacks by `WidgetId`.
  - Divider adjustments on `SplitPane` emit `UiEvent::SplitPaneMoved` carrying divider position and total extent.

### 10.7. Open native dialogs and portable pickers from the shared API

- **ID**: GH-007
- **Description**: As a workflow-focused developer, I want native file choosers, alert dialogs, and color/font pickers through the shared API for multi-step workflows.
- **Acceptance criteria**:
  - `FileChooserDialog` and `FileDialog` builders (`open`, `open_multiple`, `save`, `pick_folder`) open platform-native file choosers and report selected paths asynchronously via `UiEvent::FileDialogResponse`.
  - `AlertDialog` supports severity levels (`AlertLevel::Info`, `Warning`, `Error`) with matching OS-native icon rendering.
  - `ColorDialog` and `FontDialog` open native dialogs on GTK4 and desktop backends, with ANSI block grids and typographic attribute selectors in TUI.

### 10.8. Move tabular data across data widgets, row deltas, and clipboard

- **ID**: GH-008
- **Description**: As a data-heavy developer, I want list, table, and grid widgets with incremental row diffing and shared clipboard operations so users can manipulate tabular datasets smoothly.
- **Acceptance criteria**:
  - `DataList`, `DataGrid`, `ListView`, and `TreeView` widgets instantiate cleanly with multi-column headers, custom column widths, and item selection.
  - Keyed collection updates (`RowSet`/`RowKey`) generate efficient `RowDelta` patches, executing $O(|\Delta|)$ insertions, updates, removals, and moves in-place.
  - `Ui::copy_to_clipboard` and `Ui::paste_from_clipboard` exchange formatted text, TSV data, and file paths across every native backend.
  - Data widgets avoid whole-table re-allocations on no-op or single-cell updates.

### 10.9. Compose layouts with containers, direction, scroll, and split panes

- **ID**: GH-009
- **Description**: As a layout-conscious UI developer, I want containers with vertical and horizontal stacking, scrolling, tabs, and split panes for rich desktop layouts.
- **Acceptance criteria**:
  - A container defaults to vertical direction, switchable to horizontal via `Ui::set_container_direction`.
  - `Ui::set_container_scroll` enables vertical and horizontal scrolling across backends.
  - `Tabs` and `SplitPane` compose child hierarchies reliably with flexible proportions.
  - Auto-sized container children measure naturally from their descendants, preventing zero-height collapse.

### 10.10. Build native menus, toolbars, and keyboard shortcuts

- **ID**: GH-010
- **Description**: As an interactive app developer, I want native menu bars, context menus, toolbars, and keyboard shortcuts with cross-platform event dispatch.
- **Acceptance criteria**:
  - Menus attach to windows and items report selection through shared events.
  - `Ctrl`, `Shift`, and `Alt` shortcuts with letters, numbers, function keys, and named keys parse and render according to platform HIG conventions.
  - `Toolbar` coordinates action buttons, separators, checkable toggles, and dropdown menus with unified event dispatch.

### 10.11. Host Vulkan and Apple Metal surfaces in shared canvas widgets

- **ID**: GH-011
- **Description**: As a graphics developer, I want `VulkanCanvas` and `MetalCanvas` widgets that expose platform-native graphics handles for hardware-accelerated rendering.
- **Acceptance criteria**:
  - `VulkanCanvas` is sizable, attachable, and exposes backend-native handles on Windows and Linux (Win32 HWND/HINSTANCE, Wayland/X11 display surface; Cocoa returns `UnsupportedCapability("vulkan_surface")`).
  - `MetalCanvas` exposes native `CAMetalLayer` instances on macOS for Apple Metal pipelines.
  - Capability queries (`Ui::supports_capability`) report availability and support graceful degradation without panicking.
  - The `vulkan-demo` feature gates renderer examples so core builds remain dependency-light.

### 10.12. Author UIs declaratively and bind observable state

- **ID**: GH-012
- **Description**: As a developer, I want a declarative DSL and an observable state store with widget bindings for clean, boilerplate-free UI code.
- **Acceptance criteria**:
  - The `ui!` statement macro builds widget trees equivalent to imperative `Ui` calls with per-node attributes.
  - The `menu!` macro constructs hierarchical menu bars with keyboard shortcuts.
  - `Signal` observables propagate state changes to bound widget properties automatically.
  - Widget graphs import and export as versioned JSON without data loss.

### 10.13. Apply themes, follow system light/dark mode, and use stock art icons

- **ID**: GH-013
- **Description**: As a developer, I want theme primitives, system light/dark detection, and stock art icons so apps look visually consistent and respect OS preferences.
- **Acceptance criteria**:
  - `Theme` structures configure color palettes, font styles, and spacing metrics with runtime switching and `ThemeChanged` notifications.
  - Per-widget styling overrides allow customizing background and foreground colors across supported controls.
  - The stock art provider (`artprov.rs`) resolves context-appropriate icons (`StockIcon`, `IconRole`) across Win32 shell icons, GTK icon themes, and macOS SF Symbols.

### 10.14. Make apps accessible by keyboard, spatial focus, and assistive technology

- **ID**: GH-014
- **Description**: As a developer, I want comprehensive accessibility support: 2D spatial focus navigation, assistive labels, and deep screen reader integration.
- **Acceptance criteria**:
  - `Ui::spatial_focus_order` traverses focusable widgets in 2D reading order across wrapping flex containers (`ContainerWrap::Wrap`), satisfying WCAG 2.1 reading order criteria.
  - `Ui::set_accessible_name` and `Ui::set_accessible_description` assign explicit semantics to composite and custom widgets.
  - Platform accessibility bridges hook into AT-SPI on Linux, UI Automation on Windows, and NSAccessibility on macOS.
  - Full keyboard-only navigation traverses forms, data grids, dialogs, and menus without mouse traps.

### 10.15. Localize text, numbers, and dates across global locales

- **ID**: GH-015
- **Description**: As a developer, I want locale-aware string lookup, pluralization rules, and OS-native number and date formatting for global multi-language applications.
- **Acceptance criteria**:
  - Text widgets bind localized string keys resolved through `Localizer` fallback chains.
  - Number, currency, and date widgets format values using platform locale conventions.
  - Runtime locale switches refresh visible widget text dynamically without restarting the application process.

### 10.16. Bridge background worker tasks to the UI thread safely with panic isolation

- **ID**: GH-016
- **Description**: As a developer, I want an async task bridge so background worker tasks update the UI safely without blocking the event loop or crashing on worker panics.
- **Acceptance criteria**:
  - The async task bridge provides `UiProxy` for thread-safe cross-thread command dispatch and `TaskToken::sleep_or_cancelled` for cooperative interruptible sleeps.
  - Background worker execution is isolated with `std::panic::catch_unwind`, emitting `UiEvent::Task(TaskEvent::Failed)` on panic without leaking task handles or stranding UI state.
  - The Send/Sync policy is strictly enforced: `Ui` is `!Send`/`!Sync`, while `UiProxy` is `Send + Sync`.

### 10.17. Keep the library memory-safe, FFI-sandboxed, and privacy-preserving

- **ID**: GH-017
- **Description**: As a security-conscious developer, I want unsafe FFI isolated behind safe abstractions and zero user data persisted or transmitted by the library.
- **Acceptance criteria**:
  - All unsafe platform interactions remain encapsulated behind safe abstractions with adjacent `// SAFETY:` comments.
  - Panics crossing FFI boundaries are prevented via `catch_unwind` error boundaries.
  - The library makes zero network calls, collects no telemetry, and leaves clipboard and widget memory strictly ephemeral.

### 10.18. Keep docs, twin examples, visual linters, and parity gates in sync

- **ID**: GH-018
- **Description**: As a library maintainer, I want docs-first delivery with paired examples, visual glitch heuristics linters, and enforced parity gates for every widget.
- **Acceptance criteria**:
  - Every widget example maintains a 1:1 twin pair (`gui_widget_<name>` and `mock_widget_<name>`), enforced by `scripts/check_example_coverage.py`.
  - Automated visual glitch heuristics (`scripts/audit_visual_glitches.py`) detect dark-theme contrast inversions, crushed bounds, and unpainted gutters across committed screenshot captures.
  - All 27 checks in `python scripts/check_all.py` pass cleanly.
  - Agents adhere strictly to `docs/guides/agent-verification-contract.md`.

### 10.19. Polish DPI scaling, tooltips, cursors, and window state persistence

- **ID**: GH-019
- **Description**: As a developer, I want polish APIs for DPI scaling, tooltips, cursor styles, and multi-monitor window state persistence.
- **Acceptance criteria**:
  - DPI scale factors query connected displays via `displays.rs`.
  - Window state persistence (`window_state.rs`) saves and restores geometry and maximized state across launches with multi-monitor clamping (`clamp_to_displays`).
  - Tooltips and custom cursor styles configure seamlessly on supported interactive controls.

### 10.20. Design UIs visually with the WYSIWYG editor (native-gui-builder)

- **ID**: GH-035
- **Description**: As a developer or designer, I want a WYSIWYG visual designer desktop application so I can build widget layouts visually by dragging and dropping instead of writing code.
- **Acceptance criteria**:
  - A standalone desktop application (`apps/native-gui-builder`) runs on Windows, Linux, and macOS.
  - Widgets drag onto a visual canvas from a component palette, snapping into containers and layout hierarchies.
  - A property inspector edits widget metadata with live preview and layout convergence.
  - Designs save and load in versioned JSON format, round-tripping cleanly with validated checkout-local export.
  - Optional `tls` feature enables `https://` connections in the local AI assistant panel (`ai_chat.rs`).

### 10.21. Run Native GUI apps in web browsers via WebAssembly and HTML5 DOM

- **ID**: GH-081
- **Description**: As a web developer, I want to compile Native GUI applications to WebAssembly (`wasm32-unknown-unknown`) and render authentic semantic HTML5 controls in browsers without desktop dependencies.
- **Acceptance criteria**:
  - Compiling with `--target wasm32-unknown-unknown` and `--features web-backend` produces browser-executable Wasm artifacts.
  - Widgets map to semantic HTML5 elements (`<button>`, `<input>`, `<textarea>`, `<dialog>`, `<canvas>`) with CSS flex layout.
  - DOM event listeners forward user interactions to the `UiEvent` pump via non-blocking `requestAnimationFrame` ticks.
  - Full-stack web mode supports connecting with host services via `native-gui-host`.

### 10.22. Render applications in terminals and over SSH via cell-grid TUI

- **ID**: GH-082
- **Description**: As a CLI developer or DevOps engineer, I want a cell-grid TUI backend so my applications can run over SSH sessions and inside headless terminal emulators with crisp ANSI styling.
- **Acceptance criteria**:
  - Compiling with `--features tui-backend` enables the cell-grid terminal backend (`native-gui-tui`).
  - All 34 `WidgetKind` variants render using Unicode box-drawing characters, ANSI color styles, and terminal-adapted picker dialogs (16-color ANSI grid for `ColorDialog`, typographic toggles for `FontDialog`).
  - The terminal driver installs signal handlers and exit hooks ensuring async-signal-safe `termios` restoration on exit or panic.
  - Headless cell-grid verification runs deterministically in CI environments without allocating a physical PTY.

### 10.23. Decouple services and AI agents via application host seam and MCP

- **ID**: GH-083
- **Description**: As an application architect, I want an application host-service seam (`native-gui-host`) to decouple business services, background worker pipelines, and Model Context Protocol (MCP) agents from the UI rendering layer.
- **Acceptance criteria**:
  - `AppHost` provides typed host calls, response queues, and capability negotiation.
  - Web apps connect to local services or MCP Streamable-HTTP hosts over SSE transport with session authorization.
  - Host results dispatch as UI commands on subsequent runner ticks without mutating the `UiEvent` stream directly.
  - Decoupled mock host harnesses allow testing client application workflows completely offline.

### 10.24. Modernize macOS AppKit bindings to objc2 with MetalCanvas and VoiceOver

- **ID**: GH-084
- **Description**: As a macOS developer, I want the Cocoa backend built on modern `objc2` with Apple Metal canvas integration, Finder file drops, and VoiceOver accessibility.
- **Acceptance criteria**:
  - Backend bindings in `crates/native-gui-cocoa` utilize modern `objc2` (0.6.4), `objc2-foundation`, and `objc2-app-kit`.
  - `MetalCanvas` embeds `CAMetalLayer` instances for hardware-accelerated rendering on Apple Silicon.
  - `Ui::set_file_drop_target` registers `NSDraggingDestination` on windows and controls, emitting `UiEvent::FilesDropped`.
  - Native `NSAccessibility` protocols expose element hierarchies and spoken announcements to VoiceOver.

### 10.25. Slice widget families for modular lean compilation and minimal footprints

- **ID**: GH-085
- **Description**: As an embedded or systems developer, I want fine-grained widget-family feature slicing so unused controls and backend implementations are compiled out, yielding minimal binary footprints.
- **Acceptance criteria**:
  - Modular feature flags (`widgets-text`, `widgets-choice`, `widgets-range`, `widgets-data`, `widgets-media`, `widgets-canvas`, `widgets-containers`, `widgets-pickers`) gate widget variants and backend match arms.
  - Disabling default features compiles out unneeded widget code and eliminates dead-code bloat.
  - Attempting to instantiate a compiled-out widget returns a typed `GuiError::UnsupportedWidget` error.
  - Stripped `release-small` binary baselines on Linux GTK4 (`<= 0.90 MB`), Windows Win32 (`<= 0.85 MB`), and macOS (`<= 0.85 MB`) stay within committed budgets measured by `tools/size-probe`.

### 10.26. Calculate layout with owned flexbox engine and auto-wrapping flow containers

- **ID**: GH-086
- **Description**: As a UI developer, I want an owned, high-performance flexbox layout engine with root caching and auto-wrapping flow containers so complex, responsive UIs calculate geometry with sub-microsecond latency.
- **Acceptance criteria**:
  - The repository-owned layout engine computes natural measurements via `TextMeasure` without external solver dependencies.
  - Window root layout caching short-circuits repeated layout passes on unchanged trees, so a repeat pass costs a cache lookup instead of a full solve.
  - Auto-wrapping flex containers (`ContainerWrap::Wrap` via `Ui::set_container_wrap`) allow chips, tags, and cards to reflow cleanly across container boundaries.
  - Linear $O(N)$ subtree detachment eliminates quadratic teardown overhead during dynamic widget tree recreation.

### 10.27. Manage native drag-and-drop sessions with custom MIME and OS file drops

- **ID**: GH-087
- **Description**: As a desktop developer, I want native drag-and-drop sessions supporting in-app row reordering, custom MIME payloads, and OS file drops.
- **Acceptance criteria**:
  - Drag session lifecycle events (`DragEntered`, `DragMoved`, `DragExited`, `FilesDropped`, `DragCancelled`) dispatch with `DragSessionId`.
  - Dropping files from desktop file managers onto registered targets emits `UiEvent::FilesDropped` with canonical filesystem paths across Win32, GTK4, and Cocoa.
  - In-app text and custom MIME payloads transfer smoothly between source and target widgets.

### 10.28. Automate end-to-end tests in-process and audit visual glitch heuristics

- **ID**: GH-088
- **Description**: As a QA engineer, I want an in-process end-to-end automation test driver with locators, semantic action dispatch, and multi-backend screenshot regression harnesses so I can write reliable UI integration tests.
- **Acceptance criteria**:
  - The opt-in `e2e` feature exposes in-process `Driver`, `Locator`, and `Element` APIs across Mock, GTK, Win32, Cocoa, and TUI.
  - Tests can locate widgets, trigger clicks, enter text, assert visibility, and query live values deterministically.
  - Multi-lane screenshot baselines across Windows, Linux, macOS, Web, and TUI verify visual fidelity.
  - Automated visual linters prevent contrast inversions, layout collapse, and unpainted gutters from reaching release branches.

### 10.29. Build rich applications with advanced control substrates, tray icons, and rich text

- **ID**: GH-089
- **Description**: As a professional desktop app developer, I want `RichText` formatting runs, system tray icons, and a typed `PropertyGrid` substrate for building rich desktop applications.
- **Acceptance criteria**:
  - `RichText` supports text formatting runs, caret selection, and styled editing across supported backends.
  - `TrayIcon` renders stock 32-bit ARGB icons in the Windows notification area, FreeDesktop panel trays via DBusMenu, and the macOS status bar.
  - `PropertyGrid` provides a typed property model, transactional editing, an `AdvancedFamily` host extension seam, and `Ui::create_property_grid`, which renders the model with native editor widgets (text field, checkbox, combo box, list, date picker, color button) under `--features property-grid`; `StyledText` provides lexer styling, undo history, find and replace, markers and indicators over a native rich text control under `--features styled-text`; `WebView` hosts WebView2, `WKWebView` or WebKitGTK 6.0 with loads, history, scripts, a message bridge and a navigation policy under `--features webview`.

### 10.30. Integrate with external graphics engines via Raw Window Handle 0.6

- **ID**: GH-090
- **Description**: As a 3D graphics or game engine developer, I want raw window handle interoperability on native windows so I can attach `wgpu`, `softbuffer`, or custom Vulkan swapchains.
- **Acceptance criteria**:
  - Enabling `--features raw-window-handle` provides `Ui::window_handle` implementing `HasWindowHandle` and `HasDisplayHandle` from `raw-window-handle` 0.6.
  - Returns valid native handles across Windows Win32 (HWND), Linux GTK4 (Wayland/X11 surface), and macOS Cocoa (`NSView`).
  - External render loops can draw directly into native windows without interfering with Native GUI event dispatch.
