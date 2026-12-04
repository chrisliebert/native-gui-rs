# User Stories

Source of truth for requirements is [prd-core.md](prd-core.md) (PRD: Native GUI v1.0). Each persona below maps to one or more PRD user stories by ID.

## Persona 1: Cross-platform app developer

- **PRD ID**: GH-001

### Story
As a Rust developer, I want to define UI widgets once through a shared abstraction layer and render them natively across Windows, Linux, macOS, WebAssembly, and Terminal environments, so I can maintain one clean codebase.

### Acceptance criteria
- I can create a `Ui` instance with any supported platform backend (`MockBackend`, `Win32Backend`, `GtkBackend`, `CocoaBackend`, `WebBackend`, `TuiBackend`).
- I can create and compose all 34 shared `WidgetKind` variants through one unified API.
- The same widget graph compiles and runs across desktop targets, modern web browsers, and terminal sessions without per-platform application branching.
- Metadata enums (`WidgetKind`, `ContainerDirection`, `AlertLevel`, `Color`) round-trip cleanly with serde JSON serialization.

## Persona 2: Linux desktop developer

- **PRD ID**: GH-003

### Story
As a Linux developer, I want a modern GTK4 backend so my application uses genuine GTK widgets, native dialogs, and platform behaviors conforming to GNOME/Wayland standards.

### Acceptance criteria
- Building with `--features gtk-backend` enables the GTK4 backend (`native-gui-gtk`) on Linux.
- All core controls (`Window`, `Label`, `Button`, `TextInput`, `TextArea`, `Checkbox`, `ComboBox`, `ProgressBar`, `VulkanCanvas`) render as authentic GTK4 widgets.
- Native `GtkColorDialog` and `GtkFontDialog` provide modal picker dialogs dispatching `UiEvent::ColorSelected` and `UiEvent::FontSelected`.
- System tray icons integrate with FreeDesktop notification areas via DBusMenu / StatusNotifierItem protocols.
- Incremental collection updates apply in-place via $O(|\Delta|)$ row deltas on `GtkListBox` and data grid models without whole-table recreation.

## Persona 3: Windows desktop developer

- **PRD ID**: GH-004

### Story
As a Windows developer, I want a high-performance Win32 backend using `windows-rs` so my app renders genuine Win32 controls with native message handling and HiDPI responsiveness.

### Acceptance criteria
- Building with `--features windows-backend` enables the Win32 backend (`native-gui-win32`) on Windows.
- Standard Win32 control classes (`STATIC`, `BUTTON`, `EDIT`, `SysListView32`, `SysTreeView32`, `msctls_trackbar32`, `msctls_progress32`) instantiate directly from shared widget definitions.
- In-window menu bars adjust client area geometry dynamically via `AdjustWindowRectEx` preventing menu bar client area theft.
- Win32 `WM_DROPFILES` / `DragAcceptFiles` shell file drops and subclassed row/CAP-009 drag sessions handle file drops and transfers cleanly.
- System notification area icons render stock 32-bit ARGB pixmaps with native context menus.

## Persona 4: Library maintainer

- **PRD IDs**: GH-002, GH-018

### Story
As a library maintainer, I want headless test execution, an enforced agent verification contract, and automated visual glitch heuristics so code and layout invariants remain rock-solid across all target platforms.

### Acceptance criteria
- `MockBackend::default()` constructs with no GUI display dependency or extra backend feature flag for deterministic CI execution.
- Every widget example maintains a 1:1 twin pair (`gui_widget_<name>` and `mock_widget_<name>`), enforced by `scripts/check_example_coverage.py`.
- Automated visual glitch heuristics (`scripts/audit_visual_glitches.py`) detect dark-theme contrast inversions, crushed bounds, and unpainted gutters across committed screenshot captures.
- Parity gates across Mock, GTK4, Win32, Cocoa, Web, and TUI ensure no capability regressions enter the main branch.
- Agents follow the strict verification contract in `docs/guides/agent-verification-contract.md` before marking rows done.

## Persona 5: Interactive desktop app developer

- **PRD IDs**: GH-006, GH-010

### Story
As a developer building interactive desktop tools, I want a unified event polling and action routing API so user interactions, window lifecycle, and keyboard shortcuts dispatch cleanly without platform-specific event loops.

### Acceptance criteria
- I can poll and dispatch `UiEvent` values through `Ui::poll_event` and `Ui::dispatch_events_with`.
- Action routing with `Routes::on(id, msg)` fires exclusively for true user actions (`UiEvent::is_action()`), preventing spurious events from focus or text-edit notifications.
- Window close, resize, and `SplitPaneMoved` divider drag events propagate consistently across backends.
- Native menus and toolbars bind accelerator shortcuts (`Ctrl`, `Shift`, `Alt`) across letters, digits, and function keys with platform-native shortcut rendering.

## Persona 6: Layout-conscious UI developer

- **PRD IDs**: GH-009, GH-086

### Story
As a UI developer, I want an owned, high-performance flexbox layout engine with root caching and auto-wrapping flow containers so complex, responsive UIs calculate geometry with sub-microsecond latency.

### Acceptance criteria
- Containers default to vertical or horizontal stacking via `Ui::set_container_direction`.
- Auto-wrapping flex containers (`ContainerWrap::Wrap` via `Ui::set_container_wrap`) allow chips, tags, and cards to reflow cleanly across container boundaries.
- The repository-owned layout engine computes natural measurements via `TextMeasure` without external solver dependencies.
- Window root layout caching (`PERF-008`) short-circuits repeated layout passes on unchanged trees, dropping 10,000-node cached evaluation times to ~0.12 µs.
- Responsive containers (`SplitPane`, `Tabs`, `GroupBox`) resize and stretch children reliably without manual coordinate math.

## Persona 7: Data-heavy app developer

- **PRD ID**: GH-008

### Story
As a developer building data-intensive desktop tools, I want list, table, and grid widgets with incremental row diffing and shared clipboard operations so users can manipulate tabular datasets smoothly.

### Acceptance criteria
- `DataList`, `DataGrid`, `ListView`, and `TreeView` widgets instantiate cleanly with multi-column headers, custom column widths, and item selection.
- Keyed collection updates (`RowSet`/`RowKey`) generate efficient `RowDelta` patches, executing $O(|\Delta|)$ insertions, updates, removals, and moves in-place.
- `Ui::copy_to_clipboard` and `Ui::paste_from_clipboard` exchange formatted text, TSV data, and file paths across every native backend.
- Data widgets avoid whole-table re-allocations on no-op or single-cell updates.

## Persona 8: Workflow-focused desktop developer

- **PRD IDs**: GH-007, GH-089

### Story
As a developer building multi-step application workflows, I want native file pickers, severity alert dialogs, portable color/font choosers, and action toolbars through the shared API.

### Acceptance criteria
- `FileChooserDialog` and `FileDialog` builders (`open`, `open_multiple`, `save`, `pick_folder`) open platform-native file choosers and report selected paths asynchronously via `UiEvent::FileDialogResponse`.
- `AlertDialog` supports severity levels (`AlertLevel::Info`, `Warning`, `Error`) with matching OS-native icon rendering.
- `ColorDialog` and `FontDialog` open native dialogs on desktop platforms and appropriate fallbacks on Web/TUI.
- `Toolbar` coordinates action buttons, separators, checkable toggles, and dropdown menus with unified event dispatch.

## Persona 9: macOS desktop developer

- **PRD IDs**: GH-005, GH-084

### Story
As a macOS developer, I want a modern Cocoa/AppKit backend built on `objc2` with full Tier 1–3 widget parity, `CAMetalLayer` rendering, file drag-and-drop, and VoiceOver accessibility.

### Acceptance criteria
- Building with `--features cocoa-backend` on macOS compiles using modern `objc2`, `objc2-foundation`, and `objc2-app-kit` crates.
- `NSWindow`, `NSButton`, `NSTextField`, `NSTextView`, `NSTableView`, `NSOutlineView`, `NSBox`, and `NSSplitView` provide authentic AppKit presentation.
- `MetalCanvas` binds native `CAMetalLayer` surfaces for high-performance Apple GPU rendering.
- `Ui::set_file_drop_target` enables Finder drag-and-drop onto windows and widgets, dispatching `UiEvent::FilesDropped`.
- Native `NSAccessibility` protocols expose element hierarchies and spoken announcements to VoiceOver.

## Persona 10: Security & Concurrency-conscious developer

- **PRD IDs**: GH-016, GH-017

### Story
As a security and concurrency-conscious developer, I want safe FFI sandboxing, an isolated async worker task bridge, and zero background telemetry or data persistence.

### Acceptance criteria
- All unsafe platform interactions remain encapsulated behind safe abstractions with adjacent `// SAFETY:` comments.
- Background worker threads run inside `std::panic::catch_unwind`, ensuring panicked workers do not strand UI state or leak handles, emitting `UiEvent::Task(TaskEvent::Failed)`.
- The async task bridge provides `UiProxy` for thread-safe cross-thread command dispatch and `TaskToken::sleep_or_cancelled` for cooperative interruptible sleeps.
- The library makes zero network calls, collects no telemetry, and leaves clipboard and widget memory strictly ephemeral.

## Persona 11: Visual designer user

- **PRD ID**: GH-035

### Story
As a UI designer or developer, I want a WYSIWYG visual designer app (`native-gui-builder`) so I can compose widget layouts visually by dragging and dropping instead of hand-coding UI structures.

### Acceptance criteria
- A standalone desktop editor app (`apps/native-gui-builder`) opens on Windows, Linux, and macOS.
- Widgets drag onto a visual canvas from a component palette, snapping into containers and layout hierarchies.
- A property inspector edits widget metadata with live preview and layout convergence.
- Designs save and load in versioned JSON format, round-tripping cleanly with validated checkout-local export.
- Optional `tls` feature enables `https://` connections in the local AI assistant panel (`ai_chat.rs`).

## Persona 12: WebAssembly & Browser app developer

- **PRD ID**: GH-081

### Story
As a Rust web developer, I want to compile my native-gui application to WebAssembly (`wasm32-unknown-unknown`) and render genuine HTML5 semantic controls in web browsers without desktop dependencies.

### Acceptance criteria
- Compiling with `--target wasm32-unknown-unknown` and `--features web-backend` targets the browser seamlessly.
- Core and container widgets map to authentic semantic HTML5 elements (`<button>`, `<input>`, `<textarea>`, `<dialog>`, `<canvas>`) with CSS flex layout.
- DOM event listeners forward user interactions to the `UiEvent` pump via non-blocking `requestAnimationFrame` ticks.
- Applications can optionally connect to browser host services (`native-gui-host`) via page-local or MCP transports.

## Persona 13: Terminal & DevOps CLI developer

- **PRD ID**: GH-082

### Story
As a CLI developer or DevOps engineer, I want a cell-grid TUI backend so my applications can run over SSH sessions and inside headless terminal emulators with crisp ANSI styling.

### Acceptance criteria
- Compiling with `--features tui-backend` enables the cell-grid terminal backend (`native-gui-tui`).
- All 34 `WidgetKind` variants render using Unicode box-drawing characters, ANSI color styles, and terminal-adapted picker dialogs (16-color ANSI grid for `ColorDialog`, typographic toggles for `FontDialog`).
- The terminal driver installs signal handlers and exit hooks ensuring async-signal-safe `termios` restoration on exit or panic.
- Headless cell-grid verification runs deterministically in CI environments without allocating a physical PTY.

## Persona 14: Graphics & High-performance developer

- **PRD IDs**: GH-011, GH-090

### Story
As a graphics engine developer, I want to host hardware-accelerated Vulkan and Metal viewports inside my window hierarchy and interoperate with external renderers via `raw-window-handle` 0.6.

### Acceptance criteria
- `VulkanCanvas` provides platform-native surface handles on Windows and Linux (Win32 HWND or Wayland/X11 surface; Cocoa reports `UnsupportedCapability("vulkan_surface")`) for Vulkan renderers.
- `MetalCanvas` exposes native `CAMetalLayer` instances for Apple Metal pipelines.
- Enabling `--features raw-window-handle` provides `Ui::window_handle` implementing `HasWindowHandle` and `HasDisplayHandle` for seamless `wgpu`, `softbuffer`, and Vulkan integration.
- Hardware capability queries (`Ui::supports_capability`) provide graceful fallback degradation when GPUs are unavailable.

## Persona 15: Lean & Resource-constrained application developer

- **PRD ID**: GH-085

### Story
As an embedded or systems developer, I want fine-grained widget-family feature slicing so unused controls and backend implementations are compiled out, yielding minimal binary footprints.

### Acceptance criteria
- Modular feature flags (`widgets-text`, `widgets-choice`, `widgets-range`, `widgets-data`, `widgets-media`, `widgets-canvas`, `widgets-containers`, `widgets-pickers`) gate widget variants and backend match arms.
- Disabling default features compiles out unneeded widget code and eliminates dead-code bloat.
- Attempting to instantiate a compiled-out widget returns a typed `GuiError::UnsupportedWidget` error.
- Stripped `release-small` binary baselines on Linux GTK4 (`<= 0.90 MB`), Windows Win32 (`<= 0.85 MB`), and macOS (`<= 0.85 MB`) stay within committed budgets measured by `tools/size-probe`.

## Persona 16: Test Automation & QA engineer

- **PRD ID**: GH-088

### Story
As a QA engineer, I want an in-process end-to-end automation test driver with locators, semantic action dispatch, and multi-backend screenshot regression harnesses so I can write reliable UI integration tests.

### Acceptance criteria
- The opt-in `e2e` feature exposes in-process `Driver`, `Locator`, and `Element` APIs across Mock, GTK, Win32, Cocoa, and TUI.
- Tests can locate widgets, trigger clicks, enter text, assert visibility, and query live values deterministically.
- Multi-lane screenshot baselines across Windows, Linux, macOS, Web, and TUI verify visual fidelity.
- Automated visual linters prevent contrast inversions, layout collapse, and unpainted gutters from reaching release branches.

## Persona 17: Application Architect / Service Seam integrator

- **PRD ID**: GH-083

### Story
As an application architect, I want an application host-service seam (`native-gui-host`) to decouple business services, background worker pipelines, and Model Context Protocol (MCP) agents from the UI rendering layer.

### Acceptance criteria
- `AppHost` provides typed host calls, response queues, and capability negotiation.
- Web apps connect to local services or MCP Streamable-HTTP hosts over SSE transport with session authorization.
- Host results dispatch as UI commands on subsequent runner ticks without mutating the `UiEvent` stream directly.
- Decoupled mock host harnesses allow testing client application workflows completely offline.

## Persona 18: Internationalization & Localization specialist

- **PRD ID**: GH-015

### Story
As a localization specialist, I want locale-aware string lookup, pluralization rules, and OS-native number and date formatting so apps present natural translations across global locales.

### Acceptance criteria
- Text widgets bind localized string keys resolved through `Localizer` fallback chains.
- Number, currency, and date widgets format values using platform locale conventions.
- Runtime locale switches refresh visible widget text dynamically without restarting the application process.

## Persona 19: Accessibility-first developer

- **PRD ID**: GH-014

### Story
As an accessibility-focused developer, I want 2D spatial focus navigation, accessible names/descriptions, and deep assistive technology integration to satisfy WCAG 2.1 AA standards.

### Acceptance criteria
- `Ui::spatial_focus_order` traverses focusable widgets in 2D reading order across wrapping flex containers (`ContainerWrap::Wrap`).
- `Ui::set_accessible_name` and `Ui::set_accessible_description` assign explicit semantics to composite and custom widgets.
- Platform accessibility bridges hook into AT-SPI on Linux, UI Automation on Windows, and NSAccessibility on macOS.
- Full keyboard-only navigation traverses forms, data grids, dialogs, and menus without mouse traps.

## Persona 20: System integrator & Theming designer

- **PRD IDs**: GH-013, GH-019, GH-087

### Story
As a desktop integrator, I want system dark/light mode synchronization, custom theme tokens, window geometry persistence, and multi-monitor clamping for a seamless desktop user experience.

### Acceptance criteria
- `Theme` structures configure color palettes, font styles, and spacing metrics with runtime switching and `ThemeChanged` notifications.
- Per-widget style overrides allow custom background, foreground, and accent styling across supported widgets.
- `window_state.rs` saves and restores window size, position, and maximized state across sessions with multi-monitor clamping.
- Tooltips, cursor variants, and stock art icons (`StockIcon`, `IconRole`) provide polished platform-native affordances.
