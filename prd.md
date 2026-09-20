# PRD: native-gui-rs v1.0

## 1. Product overview

### 1.1 Document title and version

- PRD: native-gui-rs v1.0
- Version: 1.2
- Date: 2026-09-19
- Revision 1.2 (2026-09-19, maintenance sync): story-map statuses resynced to `docs/product-improvements-roadmap.md`; widget, example, and test baselines refreshed; feature-level PRD ranges extended; public claims cross-referenced to `docs/claim-evidence-ledger.md`. Revision 1.1 (2026-09-07) applied the defense remediations.
- Review: `docs/defense/prd-critical-analysis.md` (v1.1 defense review with remediation plan); later independent examinations are recorded in `docs/defense/`.
- User story IDs continue in the feature-level PRDs: `docs/prd-file-manager.md` (`GH-020`–`GH-034`), `docs/prd-photo-gallery.md` (`GH-036`–`GH-049`), `docs/prd-paint-app.md` (`GH-050`–`GH-061`), and `docs/prd-book-screenshot-integration.md` (`GH-062`–`GH-072`); new stories in this document continue from `GH-073`.

### 1.2 Product summary

`native-gui-rs` is a cross-platform native GUI library for Rust desktop applications. A developer defines a widget graph once through a shared API (`WidgetKind`, `WidgetSpec`, and `Ui<B: Backend>`), and the library compiles it down to genuine controls: Win32 on Windows, GTK4 on Linux, and AppKit/Cocoa on macOS as the Cocoa backend reaches parity. There is no webview shell and no software-drawn widget set in the v1 desktop product.

The library ships with a headless `Mock` backend that models the full widget graph, so unit tests, functional tests, and CI run on any machine without a display. Events flow through one `UiEvent` model, and dialogs (file, alert, colour, font), menus and toolbars, data grids, clipboard, a retained Canvas, and a Vulkan surface host are all available through the same backend-agnostic API.

This PRD defines the v1.0 desktop scope: close the remaining platform gap by bringing the macOS Cocoa backend to parity with Mock, GTK, and Win32, and harden the library with declarative authoring, state binding, theming, accessibility, localization, an async bridge, and polish APIs, as sequenced in `docs/product-improvements-roadmap.md` (M1–M16). Android and iOS are a separate v2+ platform program documented in `docs/mobile-platform-five-year-plan.md`; that plan does not change this PRD's v1 scope.

Progress at the 2026-09-19 sync (mirroring the roadmap's milestone table): the async bridge (M4), localization (M6), declarative macro (M8), GUI-builder round-trip (M9), drag and drop (M13), and the M16 v1 WYSIWYG designer have shipped; theming (M2/M3), state binding (M5), accessibility (M7), visual-regression tests (M10), polish APIs (M11), and the threading contract (M15) are in progress; the macOS Cocoa backend (M1) is in development with its compile and unit lanes live; motion (M12) and window-state persistence (M14) remain planned.

## 2. Goals

### 2.1 Business goals

- Make native-gui-rs the default choice for small-to-medium native Rust desktop apps by reaching practical parity across Windows, Linux, and macOS.
- Publish a stable 1.0 crate on crates.io under the MIT license with a semver-stable, backend-agnostic API.
- Grow adoption to at least three production applications and show quarter-over-quarter growth in downloads and contributors.
- Keep the project maintainable by a small team through a fully headless test strategy and an automated CI matrix.

### 2.2 User goals

- Write UI code once in Rust and render genuine native controls on every desktop operating system.
- Test complete widget graphs headlessly in CI without a display server or GUI session.
- Handle events, dialogs, menus, data grids, and clipboard through one API with no platform-specific branches.
- Build responsive, theme-aware, accessible, and localizable applications with minimal boilerplate.

### 2.3 Non-goals

- No webview or HTML/CSS rendering engine and no custom software-drawn widget set.
- No mobile, embedded, or browser targets (iOS, tvOS, Android, WASM) in v1.0.
- No non-Rust language bindings (C FFI or JavaScript) in v1.0.
- No cloud or web-hosted editor; the WYSIWYG designer ships as a local desktop application built on the library itself.
- No per-backend public APIs; every capability must be expressible through the shared model in `src/`. The single reviewed exception is typed native-handle wrappers such as `VulkanCanvasHandle`; new exceptions require a PRD revision.

### 2.4 Future platform architecture

Mobile is intentionally outside v1, but future Android and iOS work must preserve the portable widget-building surface without pretending that mobile has a desktop event loop. The mobile plan introduces a host-driven lifecycle contract for Activity/scene attach, detach, resume, suspend, restoration, and UI-thread dispatch. Desktop backends retain the blocking `DesktopEventSource` behavior used by `Ui::run_until_closed`; mobile hosts deliver lifecycle and translated control events from the OS-owned loop.

Mobile support is scenario-based rather than widget-count-based. Each capability is classified as portable, adapted to mobile conventions, or capability-gated with an explicit unsupported result. Kotlin/Java and Swift/Objective-C hosts remain private to packaging and native bridges; shared Rust application code must not depend on `Activity`, `UIView`, JNI, or Objective-C pointers. See the [mobile platform five-year plan](docs/mobile-platform-five-year-plan.md) and backlog B-101 through B-117.

## 3. User personas

### 3.1 Key user types

- Cross-platform app developer
- Linux desktop developer
- Windows desktop developer
- macOS desktop developer
- Interactive desktop app developer
- Layout-conscious UI developer
- Data-heavy app developer
- Workflow-focused desktop developer
- Library maintainer and contributor

### 3.2 Basic persona details

- **Cross-platform app developer**: Ships one Rust codebase to multiple desktop operating systems and values identical widget and event APIs over per-OS code paths.
- **Linux desktop developer**: Builds GTK-oriented apps and expects native GTK4 controls, dialogs, and Wayland/X11 support.
- **Windows desktop developer**: Builds Win32-based tools and expects standard controls such as `STATIC`, `BUTTON`, and `EDIT` plus native file dialogs.
- **macOS desktop developer**: Builds AppKit-based tools and expects Cocoa windows, alerts, panels, and pasteboard behavior once the backend ships.
- **Interactive desktop app developer**: Wires clicks, window lifecycle, and menu actions without platform-specific callback code.
- **Layout-conscious UI developer**: Composes containers with vertical/horizontal stacking, scrolling, tabs, and split panes.
- **Data-heavy app developer**: Displays lists and grids and moves tabular data through the system clipboard.
- **Workflow-focused desktop developer**: Uses file pickers and alert dialogs inside multi-step desktop workflows.
- **Library maintainer**: Adds widgets and backends, enforces the Mock-first parity convention, and keeps CI green headlessly.

### 3.3 Role-based access

- **Library consumer**: Uses only the public backend-agnostic API (`Ui`, `WidgetKind`, `UiEvent`, and `set_*` accessors) and enables exactly one backend feature.
- **Contributor**: Additionally implements the internal `Backend` trait and delivers Mock plus at least one native backend with paired examples and tests.
- **Maintainer**: Owns Cargo features, the CI matrix, releases, and parity gates, and approves new `WidgetKind` variants and API changes.

## 4. Functional requirements

- **Shared widget model** (Priority: P0)
  - `WidgetKind` covers all 30 widget kinds: `Window`, `Container`, `Label`, `Button`, `RadioButton`, `Slider`, `SpinBox`, `Separator`, `GroupBox`, `Tabs`, `Image`, `DatePicker`, `LinkLabel`, `ListView`, `TreeView`, `SplitPane`, `FileChooserDialog`, `AlertDialog`, `TextInput`, `TextArea`, `VulkanCanvas`, `Checkbox`, `ComboBox`, `ProgressBar`, `DataList`, `DataGrid`, `Canvas`, `ColorDialog`, `FontDialog`, and `Toolbar`.
  - `WidgetSpec` carries all widget metadata, plus `Color`, `ContainerDirection` (vertical/horizontal), and `AlertLevel` (info/warning/error). The metadata enums (`WidgetKind`, `Color`, `ContainerDirection`, `AlertLevel`, `ImageFit`, `FileChooserMode`, `TextAlignment`) derive serde (M16.1); `WidgetSpec` itself remains non-serde. The WYSIWYG design document round-trips as JSON in the editor example (`examples/common/wysiwyg_editor/`); moving that model into the core library is tracked in the backlog.
- **Headless mock backend** (Priority: P0)
  - Always compiled with no feature flag; models create, attach, show, property updates, and events so tests and CI run without a display.
- **Native backends, GTK4 and Win32** (Priority: P0)
  - Both implement the full `Backend` trait, reflect parent-child relationships in native containers, and map alert severity to system-native icons and types.
- **macOS Cocoa backend** (Priority: P0, headline v1.0 item)
  - Built on AppKit through the `cocoa` and `objc` crates: `NSWindow`, `NSTextField`, `NSButton`, `NSOpenPanel`, `NSAlert`, `NSPasteboard`, and the `NSApplication` run loop.
  - Tier 1 and Tier 2 widgets reach full parity; Tier 3 data grids use native table views.
  - At least 10 native examples must run on the macOS backend.
- **Events and callbacks** (Priority: P0)
  - `UiEvent` polling and dispatch with window close and resize callbacks registered by `WidgetId`.
- **Dialogs** (Priority: P0)
  - `FileChooserDialog` opens the platform file picker and reports `UiEvent::SelectionChanged { selected: Some(path) }` on pick and `None` on cancel.
  - `AlertDialog` supports `AlertLevel::Info`, `Warning`, and `Error` via `Ui::set_alert_level`.
- **Data widgets and clipboard** (Priority: P0)
  - `Ui::set_data_list_items` and `Ui::set_data_grid_rows` populate content; `Ui::copy_to_clipboard` and `Ui::paste_from_clipboard` work on every backend.
- **Containers and layout** (Priority: P0)
  - `Ui::set_container_direction` switches between vertical and horizontal; `Ui::set_container_scroll` enables scrolling; `GroupBox`, `SplitPane`, and `Tabs` compose children.
- **Menus and shortcuts** (Priority: P0)
  - Native menu APIs with selection callbacks and `Ctrl`, `Shift`, and `Alt` shortcut parsing for letters, numbers, function keys, and named keys.
- **Vulkan canvas** (Priority: P0)
  - `VulkanCanvas` exposes the backend-native host handle through `Ui::vulkan_canvas_handle`; the `vulkan-demo` feature gates renderer code.
- **Declarative authoring and state binding** (Priority: P1)
  - A macro-based declarative DSL, an observable state store with widget bindings, and JSON import/export round-trip (M5, M8, M9).
- **WYSIWYG visual designer** (Priority: P1)
  - A local desktop editor built on native-gui-rs itself, with a widget palette, drag-and-drop canvas, property inspector, live preview, and round-trip with the core JSON format (M16, GH-035).
- **Theming and system theme** (Priority: P1)
  - A `Theme` structure with palette and spacing primitives, light/dark detection, and runtime theme updates without restart (M2, M3).
- **Async bridge** (Priority: P1)
  - Task scheduling that marshals background results onto the UI thread, with a documented Send/Sync contract (M4, M15).
- **Accessibility** (Priority: P1)
  - Focus order, assistive labels, and keyboard-only navigation across widget classes (M7).
- **Localization** (Priority: P1)
  - Locale-aware text, number, and date formatting with runtime locale changes (M6).
  - Scope: locale injection for every text-bearing widget plus OS-native number and date formatting; at least `en` plus each OS's default locales at launch.
- **Visual regression testing** (Priority: P1)
  - Deterministic Mock snapshot tests covering at least 15 widgets, integrated with the L0–L4 test matrix (M10).
- **Polish APIs** (Priority: P2)
  - DPI scale factor, icons, tooltips, window state persistence, basic motion, and drag-and-drop (M11–M14).

## 5. User experience

### 5.1 Entry points & first-time user flow

- Install with `cargo add native-gui-rs`; the crate has no default backend features, so the Mock backend is always available.
- Follow `docs/tutorial.md` to create a window with a button in minutes.
- Run `cargo run --example mock_demo` for an immediate headless demo, then browse `examples/` for per-widget native and mock pairs.

### 5.2 Core experience

- **Define the widget graph**: Create a `Ui`, add a `Window`, compose `Container` children, and create widgets with optional titles; every widget receives a `WidgetId`.
  - Deterministic, error-checked creation makes mistakes visible immediately instead of at render time.
- **Configure widgets**: Use `Ui::set_*` accessors that validate the widget kind and return `GuiError::UnsupportedWidget` on mismatch.
  - One property API per capability, identical across every backend.
- **Show and interact**: Call `show`, then poll `UiEvent` for clicks, text changes, and selections, with close and resize callbacks available.
  - Native controls, menus, and dialogs preserve each platform's look and feel.
- **Test headlessly**: Swap in `MockBackend` to assert widget counts, properties, and events in CI.
  - The entire interaction model is verifiable without a display.

### 5.3 Advanced features & edge cases

- Feature gating: no backend is enabled by default, and `gtk-backend` and `windows-backend` are OS-exclusive so they can never be combined.
- `vulkan-demo` gates renderer code so default builds stay dependency-light.
- Edge cases behave deterministically: file picker cancel returns `None`, wrong-kind `set_*` calls return `GuiError::UnsupportedWidget`, and missing widget IDs return `GuiError::WidgetNotFound`.
- `VulkanCanvasHandle` varies by platform (Win32, Wayland/X11, macOS); Mock returns no surface.

### 5.4 UI/UX highlights

- Genuine native fidelity: real Win32, GTK4, and AppKit controls, menus, dialogs, and icons.
- One consistent naming pattern (`create`, `set_*`, `UiEvent`) across all 30 widget kinds.
- Paired native and headless examples (indexed in `docs/example-gallery.md`) plus the single screenshot gallery (`docs/screenshot-gallery.md`) demonstrate every widget.

## 6. Narrative

A Rust developer picks native-gui-rs for a small desktop tool. She defines one window with a menu bar, a split-pane layout, and a data grid in a few dozen lines of code, then runs the same program in CI through the Mock backend to test every interaction. Her Linux users get GTK4 controls, her Windows users get Win32 controls, and once the v1.0 macOS backend lands, her Apple users get AppKit controls, all from the same widget graph. File dialogs, alerts, clipboard, and Vulkan rendering work through one event API with no platform-specific code. As the library matures, she adopts declarative bindings, theming, and the async bridge without rewriting her core UI, and ships a fast, native-feeling application on three platforms from one codebase.

## 7. Success metrics

### 7.1 User-centric metrics

- Time from `cargo add native-gui-rs` to a first native window under five minutes on Linux, Windows, and macOS, measured by a scripted, timed run of `docs/tutorial.md` on a clean machine per OS.
- All 30 widget kinds available through the same API on every shipped backend.
- Every `gui_*` example has a matching `mock_*` counterpart.

### 7.2 Business metrics

- 1.0 published on crates.io with a semver-stable public API.
- At least three production applications adopted by one quarter after v1.0, tracked in `ADOPTERS.md` maintained with each release.
- Quarter-over-quarter growth in downloads and contributors, with every P0 requirement closed before the 1.0 release.

### 7.3 Technical metrics

- CI green across the full OS and backend matrix (`MATRIX-001`–`MATRIX-007`, levels L0–L4).
- `cargo check --examples` passes for every example pair (117 example binaries in `examples/` at the 2026-09-19 sync; the ratio of passing examples, not the count, is the gate).
- The macOS backend runs at least 10 native examples covering every Tier 1 and Tier 2 widget kind.
- The test suite grows with every widget from the 2026-09-19 baseline of 223 library tests (228 with the `advanced-controls` family), 26 functional flow scenarios, 1 probe, and 9 doctests.
- Parity coverage — the share of (widget x capability) cells passing their lanes in `docs/testing-matrix.md`, tracked per capability family in the book's Appendix C matrix and per public claim in `docs/claim-evidence-ledger.md` — reaches 100% for P0 cells and at least 90% overall.
- Every new unsafe block is isolated in backend modules and documented, with a CI test asserting no panic crosses an FFI boundary.

### 7.4 Release criteria for v1.0

- Every P0 story in section 10 is closed with its acceptance criteria verified in CI.
- The public API freezes at 1.0: breaking changes require a 2.0, and deprecated APIs carry two minor-version notices before removal.
- All public items have rustdoc coverage and every `set_*` accessor has a doctest.
- The four-backend parity gate passes (GH-018), including the macOS matrix cells.
- No L0–L3 test fails on any OS in the CI matrix.
- `ADOPTERS.md` exists and is updated in the release checklist.
- Every public support or parity claim touched by the release has a row in `docs/claim-evidence-ledger.md` whose evidence backs it, per the claim-evidence review step in `docs/release-checklist.md`.

## 8. Technical considerations

### 8.1 Integration points

- Shared model: `src/widgets.rs` (`WidgetKind`, `WidgetSpec`, `Color`, `ContainerDirection`, `AlertLevel`), `src/ui.rs` (`Ui<B>` and the `Backend` trait contract), `src/events.rs` (`UiEvent`), `src/error.rs`, `src/menus.rs`, and the capability modules `src/theme.rs`, `src/i18n.rs`, `src/state.rs`/`src/bindings.rs`, `src/declarative.rs`, `src/async_ui.rs`, `src/focus.rs`/`src/access.rs`, `src/artprov.rs`, `src/displays.rs`, `src/routes.rs`, `src/toolbar.rs`, `src/pickers.rs`, and `src/properties.rs`/`src/advanced.rs`.
- Backends: `src/backend/mock.rs` (always compiled), `linux_gtk.rs`, `windows_win32.rs`, and `macos_cocoa.rs` (in development).
- Feature flags in `Cargo.toml`: `default = []`, `gtk-backend`, `windows-backend`, `cocoa-backend`, and `vulkan-demo`, plus the advanced-control families (`property-grid`, `styled-text`, `webview`, aggregate `advanced-controls`) and the host-only `bench` benchmark toolchain, with OS-target gates keeping native backends mutually exclusive.
- Tooling: `.github/workflows/ci.yml` and `.github/workflows/safety-evidence.yml`, `scripts/run_mock_widget_examples.sh`, the capture lanes (`scripts/capture_gui_widget_screenshots.sh`, `scripts/capture_linux_xfce4_screenshots.sh`, `scripts/capture_windows_screenshots.ps1`, `scripts/capture_macos_screenshots.sh`), `scripts/safety_evidence.sh`, and `plan/infrastructure-testing-matrix-1.md`.
- Feature-level PRDs: `docs/prd-file-manager.md` (GH-020–GH-034), `docs/prd-photo-gallery.md` (GH-036–GH-049), `docs/prd-paint-app.md` (GH-050–GH-061), `docs/prd-book-screenshot-integration.md` (GH-062–GH-072), and `docs/wysiwyg-editor-design.md` (M16, GH-035).
- Public claims and their evidence levels are recorded in `docs/claim-evidence-ledger.md`.
- macOS dependencies: `cocoa` 0.26.1 and `objc` 0.2, gated to macOS targets (`objc2`/`objc2-app-kit` migration planned).

### 8.2 Data storage & privacy

- The library holds widget graphs in process memory only and performs no telemetry, no network calls, and no logging of user content.
- Clipboard data passes through OS APIs and is never persisted by the library.
- File dialog and alert APIs expose only paths and user-selected values.

### 8.3 Scalability & performance

- Rendering and event handling must not block the UI thread; the async bridge marshals background results onto the UI thread.
- Data widgets accept batch updates so large tables avoid per-cell API churn.
- Property changes update `WidgetSpec` metadata and are applied on the next backend sync.
- Performance budgets: individual widget graph mutations complete in under 100 us on Mock with 10,000 nodes, and `poll_event` dispatch completes in under 1 ms; enforced by CI benchmarks. Measured 2026-09-13 (`benches/`, backlog B-326): mutations 26-103 ns, `poll_event` 60-93 ns, flat 10,000-node tree construction 28-40 ms, layout 1.2-1.3 ms per pass — budgets validated with ~1,000x margin; results in `docs/benchmark-results.md`.

### 8.4 Potential challenges

- macOS CI runners add cost, and AppKit behavior can drift between SDK versions.
- Unsafe Objective-C messaging must remain encapsulated behind safe Rust abstractions.
- Parity drift across four backends requires the L0–L4 matrix plus Mock snapshot tests.
- Feature-gating mistakes are prevented by OS-target gates in `Cargo.toml`.
- Vulkan surface handles differ per platform and must stay inside the canvas abstraction.

## 9. Milestones & sequencing

### 9.1 Project estimate

- Large: about 34 weeks for the full v1.0 scope (roadmap M1–M16).

### 9.2 Team size & composition

- Core team of one Rust engineer plus a part-time reviewer, with occasional contributors for macOS and accessibility work.
- Capacity decision (2026-09-07; status synced 2026-09-19): the primary engineer's epic order is the macOS backend (M1) first, then the WYSIWYG editor (M16). The file-manager example (GH-020–GH-034) shipped through contributor workstreams (`docs/backlog.md` B-022–B-028), and the same pattern delivered the photo-gallery, paint, WYSIWYG-shell, and showcase workstreams in parallel because their cores are backend-agnostic; the shared library-gap designs feed the same doc-first backlog as M16.1, so canvas, toolbar, and event work is designed once and shared.

### 9.3 Suggested phases

- **Phase 1**: macOS backend parity and theming foundation (M1–M3), about 8 weeks.
  - Key deliverables: a `macos_cocoa.rs` backend implementing the full `Backend` trait; parity tests; at least 10 native examples on macOS; a `Theme` structure with light/dark variants and runtime switching.
- **Phase 2**: Async, state binding, and accessibility (M4, M5, M7), about 8 weeks.
  - Key deliverables: a UI-thread task bridge; an observable state store with widget bindings; focus order, labels, and keyboard navigation.
- **Phase 3**: Declarative authoring, the WYSIWYG editor, and visual testing (M8–M10, M16), about 12 weeks.
  - Key deliverables: a declarative macro DSL; JSON import/export round-trip; a local WYSIWYG editor with palette, drag-and-drop canvas, property inspector, and live preview; a snapshot harness covering at least 15 widgets.
- **Phase 4**: Localization and polish (M6, M11–M15), about 6 weeks.
  - Key deliverables: locale-aware text and formatting; DPI, tooltip, and icon APIs; window state persistence; a documented Send/Sync policy.

## 10. User stories

GH-020–GH-034 live in `docs/prd-file-manager.md`, GH-036–GH-049 in `docs/prd-photo-gallery.md`, GH-050–GH-061 in `docs/prd-paint-app.md`, and GH-062–GH-072 in `docs/prd-book-screenshot-integration.md`. The story map assigns milestones, priorities, and statuses, synced 2026-09-19 against `docs/product-improvements-roadmap.md`.

| Story | Milestone | Priority | Status |
|---|---|---|---|
| GH-001 Shared widget model | shipped | P0 | Shipped |
| GH-002 Headless mock backend | shipped | P0 | Shipped |
| GH-003 GTK4 backend | shipped | P0 | Shipped |
| GH-004 Win32 backend | shipped | P0 | Shipped |
| GH-005 macOS Cocoa backend | M1 | P0 | In development (compile + unit lanes live) |
| GH-006 Events and callbacks | shipped | P0 | Shipped |
| GH-007 Native dialogs | shipped | P0 | Shipped |
| GH-008 Data widgets and clipboard | shipped | P0 | Shipped (Cocoa pending GH-005) |
| GH-009 Containers and layout | shipped | P0 | Shipped |
| GH-010 Menus and shortcuts | shipped | P0 | Shipped |
| GH-011 Vulkan canvas | shipped | P0 | Shipped (macOS surface pending GH-005) |
| GH-012 Declarative and state binding | M5, M8, M9 | P1 | Partially shipped (M8, M9 shipped; M5 in progress) |
| GH-013 Theming | M2, M3 | P1 | In progress |
| GH-014 Accessibility | M7 | P1 | In progress (AT runtime lanes pending) |
| GH-015 Localization | M6 | P1 | Shipped |
| GH-016 Async bridge | M4, M15 | P1 | Shipped (M4; M15 in progress) |
| GH-017 Safety and privacy | all milestones | P0 | Ongoing (CI-gated) |
| GH-018 Docs, examples, parity gates | all milestones | P0 | Ongoing |
| GH-019 Polish APIs | M11–M14 | P2 | In progress (M11 in progress; M13 shipped; M12, M14 planned) |
| GH-035 WYSIWYG editor | M16 | P1 | Shipped (v1) |

### 10.1. Define widgets once and render natively everywhere

- **ID**: GH-001
- **Description**: As a cross-platform app developer, I want to define UI widgets once through a shared API and render them natively on Linux, Windows, and macOS, so I can maintain one codebase.
- **Acceptance criteria**:
  - I can create a `Ui` instance with a platform backend.
  - I can create and compose all 30 `WidgetKind` variants through one API.
  - The same widget graph compiles on Linux, Windows, and macOS targets without platform-specific code.
  - The metadata enums (`WidgetKind`, `Color`, `ContainerDirection`, `AlertLevel`, `ImageFit`, `FileChooserMode`, `TextAlignment`) serialize with serde (M16.1), and the WYSIWYG design document round-trips as JSON without loss (GH-035).

### 10.2. Test widget graphs headlessly with the mock backend

- **ID**: GH-002
- **Description**: As a library maintainer, I want a headless Mock backend that models the full widget graph, so unit and functional tests run in CI without a display.
- **Acceptance criteria**:
  - `MockBackend::default()` constructs with no GUI dependency and no feature flag.
  - `Ui::new`, `create`, `attach`, and `show` succeed and are observable via `widget_count()`, `widget(...)`, and `backend().shown`.
  - `set_*` updates are reflected in the mocked widget metadata.
  - All functional flow tests pass in CI on every operating system.

### 10.3. Render native GTK4 controls on Linux

- **ID**: GH-003
- **Description**: As a Linux developer, I want a GTK4 backend so my app uses native GTK widgets and behaviors.
- **Acceptance criteria**:
  - Building with `--features gtk-backend` enables GTK4 backend code on Linux.
  - `Window`, `Label`, `Button`, `TextInput`, `TextArea`, `VulkanCanvas`, and `Checkbox` are visible and operable via GTK4.
  - Parent-child relationships are reflected in GTK containers and windows.
  - Alert levels map to system-native GTK message types.

### 10.4. Render native Win32 controls on Windows

- **ID**: GH-004
- **Description**: As a Windows developer, I want a Win32 backend using `windows-rs` so my app can render native Win32 controls.
- **Acceptance criteria**:
  - Building with `--features windows-backend` enables Win32 backend code on Windows.
  - A native Win32 window can be created, shown, and updated through the abstraction API.
  - Common controls (`STATIC`, `BUTTON`, `EDIT`) are creatable from shared widget definitions.
  - Alert levels map to system-native Win32 message icons.

### 10.5. Ship macOS Cocoa backend parity

- **ID**: GH-005
- **Description**: As a macOS developer, I want a Cocoa backend built on AppKit so the same widget graph renders as native macOS controls.
- **Acceptance criteria**:
  - Building with `--features cocoa-backend` on macOS links AppKit without extra configuration.
  - `NSWindow` windows can be created, shown, and updated through the shared API.
  - Tier 1 and Tier 2 widgets map to AppKit equivalents such as `NSTextField` and `NSButton`; Tier 3 data grids use native table views.
  - `NSOpenPanel`, `NSAlert`, and `NSPasteboard` implement file chooser, alert, and clipboard behavior.
  - `UiEvent` polling dispatches through the `NSApplication` run loop.
  - At least 10 `gui_*` examples run on the macOS backend, chosen so every Tier 1 and Tier 2 widget kind is exercised by at least one example.

### 10.6. Handle events through one API

- **ID**: GH-006
- **Description**: As an interactive app developer, I want a shared event and callback API so clicks, resize, close, and menu actions work without platform-specific code.
- **Acceptance criteria**:
  - I can poll and dispatch `UiEvent` values through one API.
  - I can register window close and resize callbacks by `WidgetId`.
  - Menu item selections arrive as events carrying the selected menu ID.
  - Event ordering follows the documented per-widget event contract, and the L1 event tests pass identically on every backend.

### 10.7. Open native dialogs from the shared API

- **ID**: GH-007
- **Description**: As a workflow-focused developer, I want native file chooser and alert dialogs through the shared API for file picking and user-facing errors.
- **Acceptance criteria**:
  - `FileChooserDialog` opens the platform file picker and reports `UiEvent::SelectionChanged { selected: Some(path) }` on pick and `None` on cancel.
  - `AlertDialog` supports `AlertLevel::Info`, `Warning`, and `Error` via `Ui::set_alert_level`.
  - Each backend shows a native alert icon matching the selected severity level.

### 10.8. Move tabular data across data widgets and the clipboard

- **ID**: GH-008
- **Description**: As a data-heavy developer, I want list and grid widgets with shared clipboard operations so users can copy and paste tabular data across views without platform-specific code.
- **Acceptance criteria**:
  - `DataList` and `DataGrid` are creatable from `WidgetKind`.
  - Content populates via `Ui::set_data_list_items` and `Ui::set_data_grid_rows`.
  - `Ui::copy_to_clipboard` and `Ui::paste_from_clipboard` work across the Mock, GTK, Win32, and Cocoa backends.

### 10.9. Compose layouts with containers, direction, and scroll

- **ID**: GH-009
- **Description**: As a layout-conscious UI developer, I want containers with vertical and horizontal stacking, scrolling, tabs, and split panes for richer layouts.
- **Acceptance criteria**:
  - A container defaults to vertical direction.
  - `Ui::set_container_direction` switches between vertical and horizontal and is applied by every backend.
  - `Ui::set_container_scroll` enables vertical and horizontal scrolling.
  - `Tabs` and `SplitPane` compose children from shared widget definitions.

### 10.10. Build native menus with shortcuts

- **ID**: GH-010
- **Description**: As an interactive app developer, I want native menu APIs with selection callbacks and keyboard shortcuts.
- **Acceptance criteria**:
  - Menus attach to windows and items report selection through shared events.
  - `Ctrl`, `Shift`, and `Alt` shortcuts with letters, numbers, function keys, and named keys parse consistently.
  - Shortcut labels render in each platform's native menu style.

### 10.11. Host a Vulkan surface in a shared canvas widget

- **ID**: GH-011
- **Description**: As a graphics developer, I want a `VulkanCanvas` widget that exposes the backend-native host handle for Vulkan rendering.
- **Acceptance criteria**:
  - `VulkanCanvas` is creatable, sizable via `Ui::set_size`, and attachable to containers or windows.
  - `Ui::vulkan_canvas_handle` returns Win32 hwnd/hinstance, Wayland/X11 surfaces, or the macOS layer as available; Mock returns no surface.
  - The `vulkan-demo` feature gates renderer code so non-Vulkan builds compile.

### 10.12. Author UIs declaratively and bind state

- **ID**: GH-012
- **Description**: As a developer, I want a declarative DSL and an observable state store with widget bindings for less boilerplate.
- **Acceptance criteria**:
  - A macro-based DSL builds widget trees equivalent to imperative `Ui` calls.
  - An observable store propagates field changes to bound widget properties.
  - Counter and form examples demonstrate two-way binding.
  - Widget graphs import and export as JSON without loss.

### 10.13. Apply themes and follow the system light/dark setting

- **ID**: GH-013
- **Description**: As a developer, I want theme primitives plus system theme detection so apps look consistent and respect light/dark preferences.
- **Acceptance criteria**:
  - A `Theme` structure carries palette and spacing primitives.
  - Light and dark variants apply to every widget whose kind accepts `set_background_color`; the widget set is documented in `docs/widget-reference.md`.
  - Runtime theme changes update the UI without a process restart.

### 10.14. Make apps accessible by keyboard and assistive technology

- **ID**: GH-014
- **Description**: As a developer, I want accessibility support: focus order, assistive labels, and keyboard navigation across widget classes.
- **Acceptance criteria**:
  - Every interactive widget exposes an assistive label.
  - Focus traverses the widget graph in container order.
  - Keyboard-only navigation works across all key widget classes on each native backend.
  - Conformance is checked against the accessibility checklist owned by `docs/test-plan.md` on every native backend.

### 10.15. Localize text and formats

- **ID**: GH-015
- **Description**: As a developer, I want locale-aware text and formatting APIs for multi-language apps.
- **Acceptance criteria**:
  - Text widgets accept localized strings through one API.
  - Number and date formatting respects the active locale.
  - Runtime locale changes update visible widgets without a rebuild.

### 10.16. Bridge background work to the UI thread safely

- **ID**: GH-016
- **Description**: As a developer, I want an async bridge so background tasks update the UI without blocking or racing it.
- **Acceptance criteria**:
  - A task scheduling API marshals results onto the UI thread.
  - Non-blocking network and disk examples keep the UI responsive.
  - The Send/Sync policy is documented and compile-time enforced where possible.

### 10.17. Keep the library memory-safe and privacy-preserving

- **ID**: GH-017
- **Description**: As a security-conscious developer, I want unsafe FFI isolated behind safe abstractions and no user data persisted or transmitted by the library.
- **Acceptance criteria**:
  - All unsafe Objective-C, Win32, and GTK interaction stays inside backend modules with documented safety comments.
  - A CI test asserts no panic escapes an FFI boundary: backend entry points run inside `catch_unwind` with injected panics, and unwinds convert to `GuiError` instead of propagating.
  - The library performs no network calls, telemetry, or logging of widget values or clipboard content.
  - Clipboard data passes through OS APIs and is never written to disk by the library.

### 10.18. Keep docs, examples, and parity gates in sync

- **ID**: GH-018
- **Description**: As a library maintainer, I want docs-first delivery with paired examples and an enforced parity gate for every widget.
- **Acceptance criteria**:
  - Every widget has a native (`gui_widget_<name>`) and a headless (`mock_widget_<name>`) example.
  - `docs/widget-reference.md` and the README widget table match the widget set.
  - A widget is only considered done with Mock, GTK, and Win32 parity, with Cocoa parity required for v1.0.
  - Mock snapshot tests cover at least 15 widgets and prevent visual regressions.

### 10.19. Polish DPI, icons, tooltips, window state, motion, and drag-and-drop

- **ID**: GH-019
- **Description**: As a developer, I want polish APIs for DPI scaling, icons, tooltips, window state persistence, basic motion, and drag-and-drop.
- **Acceptance criteria**:
  - Scale factor, icon, and tooltip setters exist for applicable widgets.
  - Window geometry and state save and restore across launches.
  - Basic transitions run with timing callbacks without blocking input.
  - In-app and OS file drag-and-drop work on native backends, demonstrated by the M13 example pair and the L4 checklist.

### 10.20. Design UIs visually with a WYSIWYG editor

- **ID**: GH-035
- **Description**: As a developer, I want a WYSIWYG visual designer so I can build widget layouts by dragging and dropping instead of writing code.
- **Acceptance criteria**:
  - A local desktop editor app, built on native-gui-rs itself, opens on each supported OS.
  - Widgets drag onto a canvas from a palette and snap into containers.
  - A property inspector edits widget metadata (`WidgetSpec` fields) with live preview.
  - Designs save and load as the same JSON format the core library round-trips, and import into app code without changes.
  - The editor follows the detailed design in `docs/wysiwyg-editor-design.md`.
