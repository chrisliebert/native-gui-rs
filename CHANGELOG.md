# Changelog

All notable changes to this project are documented in this file.

The format is based on Keep a Changelog.

## [Unreleased]

### Added
- Native Windows accessibility bridge (CAP-001c, B-206): `Window`, `Container`, `SplitPane`, `Canvas`, and `DataGrid` answer `WM_GETOBJECT` with an `IAccessible` object serving accessible name/description/role/state/default action (plus location and hit-testing) from live shared metadata, so `Ui::set_accessible_name`/`set_accessible_description` apply immediately; standard controls keep the system object and return the typed `GuiError::UnsupportedCapability` error (override tracked in B-221). Verified at runtime via `cargo test --features windows-backend --lib accessible` (`AccessibleObjectFromWindow`).
- Portable desktop accessibility model (CAP-001a, B-204): `AccessibleRole` roles for every `WidgetKind`, `AccessibilitySpec` (name/description/role) on `WidgetSpec`, derived `AccessibilityState`, per-role `AccessibleAction` metadata, `Ui::set_accessible_name` / `set_accessible_description` / `accessibility` accessors, and a typed `GuiError::UnsupportedCapability` default so backends without a native accessibility bridge fail loudly; GTK/Win32/Cocoa application is tracked in B-205/B-206/B-207.
- Fully native `DataGrid` support in GTK and Win32 mirroring `wxGrid` capabilities:
  - Custom 2D rendering loop (Cairo in GTK, GDI in Win32) supporting million-row virtual scrolling.
  - Frozen panes (locked row/column headers).
  - Selection and Hit-Testing (programmatic multi-select, cell click events, and native blue highlight rendering).
  - Formatted renderers (dynamic per-cell background color, text color, alignment, and native font resolution via `GridCellAttr`).
  - Inline Cell Editors (spawned floating `EDIT` in Win32 and `gtk::Popover`/`gtk::Entry` in GTK) for WYSIWYG data model mutations.
- Added DataGrid structural events: `GridCellClicked`, `GridSelectionChanged`, `GridCellEditingFinished`.
- Added screenshot manifests and gallery automation, expanded Windows screenshot capture coverage, and captured Linux widget screenshots for the example gallery.
- Added detailed advanced-controls test planning, migration-spike research, and expanded testing-matrix coverage for the new DataGrid behavior.
- New `TextArea` widget kind for multiline text input across mock, GTK, and Win32 backends.
- New `VulkanCanvas` widget kind for a native drawable host surface across mock, GTK, and Win32 backends.
- New `FileChooserDialog` widget kind with native file selection dialogs in GTK and Win32 backends.
- New `AlertDialog` widget kind with severity support via `AlertLevel::{Info, Warning, Error}` and native system icons on GTK/Win32.
- New shared widget kinds across mock, GTK, and Win32 backends: `RadioButton`, `Slider`, `SpinBox`, `Separator`, `GroupBox`, `Tabs`, `Image`, `DatePicker`, `LinkLabel`, `ListView`, `TreeView`, and `SplitPane`.
- New API `Ui::set_alert_level` for configuring `AlertDialog` severity.
- New shared setter APIs: `Ui::set_value`, `Ui::set_range`, `Ui::set_step`, `Ui::set_selected_index`, `Ui::set_image_source`, `Ui::set_date_value`, and `Ui::set_link_url`.
- New event variants: `UiEvent::ValueChanged`, `UiEvent::DateChanged`, and `UiEvent::LinkActivated`.
- New dialog examples: `gui_widget_file_chooser_dialog`, `gui_widget_alert_dialog`, and `mock_widget_alert_dialog`.
- New native and mock per-widget examples for all Tier 1/2/3 roadmap widgets.
- New functional test coverage for end-to-end creation and metadata updates across all tier widgets.
- Added macOS development agent skills: `cocoa-backend` (AppKit widget mapping, `MacosBackend` architecture, objc2 vs deprecated `cocoa`/`objc` guidance) and `macos-verify` (cross-target verification lanes runnable from Windows/Linux), cross-linked from the `add-widget`/`test-matrix` skills and the Backlog Dev agent.
- New macOS (Cocoa) backend core (B-178): `MacosBackend` implements the shared `Backend` trait with real AppKit controls for `Window`/`Container`/`Button`/`Label`/`TextInput`/`Checkbox`/`RadioButton`, widget lifecycle (`add_child`/`reparent`/`show`/`hide`/`remove`/`set_text`/`set_checked`/`set_enabled`/`set_size`/`set_position`/`set_tooltip`/`activate`), top-left→AppKit coordinate conversion, `data_dir`, and a non-blocking AppKit event pump. Unmapped operations fail with structured errors (no silent no-ops) pending B-179/B-180.
- `cocoa-backend` is now a real, opt-in feature: it enables the optional macOS `cocoa`/`objc` dependencies and gates `src/backend/macos_cocoa.rs`, matching the GTK/Win32 model. Cross-target `cargo check --target aarch64-apple-darwin --features cocoa-backend` (lib and examples) passes from Windows/Linux hosts; runtime behavior remains verifiable only on a macOS host or CI.
- macOS (Cocoa) events, menus, and dialogs (B-179): button clicks and menu selections are translated through runtime-declared Objective-C target classes into `UiEvent::Clicked`/`MenuItemSelected`, windows get a delegate for `WindowClosed`/`WindowResized`, `create_menu`/`add_submenu`/`create_menu_item` build the `NSMenu` app menu bar with `Ctrl`/`Shift`/`Alt` shortcut parsing, `show_confirm_dialog` uses an app-modal `NSAlert`, the clipboard uses `NSPasteboard`, and `Ui::activate` drives `performClick:`. Context menus and row drag/drop remain structured errors (B-189).
- macOS (Cocoa) basic-control catalog (B-190): Slider, SpinBox, Separator, GroupBox, ProgressBar, TextArea, ComboBox, Tabs, Image, DatePicker, and LinkLabel now map to native AppKit controls with working `set_value`/`set_range`/`set_step`/`set_selected_index`/`set_text`/`set_image_source`/`set_date_value`/`set_link_url`; tab children become `NSTabView` pages and links emit `LinkActivated`. Collections, dialogs, and Canvas remain structured errors (B-191).
- macOS (Cocoa) dialog/canvas catalog (B-191): `SplitPane` maps to `NSSplitView` (with `set_container_direction` driving `NSSplitView.vertical`), `FileChooserDialog` runs an app-modal `NSOpenPanel` from its native button and reports the chosen path as `SelectionChanged`, `AlertDialog` shows its message as an `NSAlert` with an `NSAlertStyle` per level (`set_alert_level`), `Canvas` is a runtime-declared `NGRSCanvasView` that replays `CanvasScene` Rect/Line/Text/Image primitives in a flipped `drawRect:` (`set_canvas_scene` redraws), `set_background_color` paints through a layer-backed view, and `VulkanCanvas` returns a structured `UnsupportedWidget` (no portable Vulkan on macOS). The `NSTableView`/`NSOutlineView` collection bridge stays deferred (B-200) pending a live macOS smoke.
- Controls-lab example pair (B-145): `examples/common/controls_lab.rs` holds a 27-entry categorized catalog with search, selection, preview state, and event-log formatting; `gui_controls_lab` exposes it natively (filter input, category/entry lists, live preview, inspector controls, reset, event log) and `mock_controls_lab` walks 34 scenarios headlessly. Both are wired into the example runners and the testing matrix.
- Canvas API RFC and compile prototype (B-120): `docs/canvas-api-rfc.md` freezes the migration-first drawing model (dedicated Canvas scope, top-left 96-DPI DIP coordinates, owned `f32` geometry, immutable scenes with internal `Arc`, synchronous record-time validation, `content_size` vs `CanvasMetrics.viewport`, `CanvasDamage`, capability tiers, explicit non-goals, and the legacy `CanvasScene` compatibility plan), with `examples/canvas_api_prototype.rs` as the backend-free compile prototype (`CanvasScene::record`/`CanvasRecorder`, 6 validation tests).
- Backend contributor guide (B-152): new `docs/backend-development.md` documents the shared `Backend` seam, per-backend internals (Win32 message bridge/subclassing/properties/GDI painting, GTK4 widget mapping and main-context pump, Cocoa runtime classes and retain rules), unsafe FFI boundary rules, platform quirks, and the verification lanes reachable from any host; linked from `CONTRIBUTING.md`.
- Flow-layout surface (B-167): the declarative `Node` gained taffy-backed `flex_wrap`, `align_items`, `justify_content`, and `align_content` builders, with Mock layout tests covering wrap-and-reflow on resize and space-between/center alignment; `native_gui_rs::taffy` is re-exported so style types are reachable from consumers.
- Shared localization model (B-184): new `native_gui_rs::i18n` with `Locale` normalization, `MessageCatalog` (simple + plural messages), and a `Localizer` implementing the frozen fallback chain (exact tag → language → default → key), deterministic CLDR-lite plural rules (English and Slavic families), number/date formatting from small in-module locale data with passthrough for unknown input, runtime `set_locale` switches, and deduplicated missing-key tracking. New headless walkthrough `mock_i18n` (17 scenarios) incl. a Mock `Ui` re-render on locale change.
- Declarative `ui!` macro and observable `Signal::update` (B-151): `native_gui_rs::ui!` compiles a terse block (`window root: "Title" => { label greeting: "Hello", container form: { ... } }`) into direct `Ui::create`/`Ui::attach` calls with caller-scope id bindings and depth-first creation, plus a `any name: [WidgetKind::X]` escape hatch; `Signal` gained `update` for functional mutations that notify once per real change. New headless walkthrough `mock_ui_macro` (13 scenarios) covers tree wiring, event round-trips, and store notifications.
- Preferences example pair (B-146): `examples/common/preferences_core.rs` provides a versioned settings model with per-field validation, reset/revert, dirty tracking, and atomic persistence; `gui_preferences` renders tabbed General/Editor/Advanced pages with a collapsible advanced section and Save/Reset/Revert, while `mock_preferences` walks 24 scenarios (round-trip, foreign schema version, malformed JSON, failed writes) headlessly.
- Background-task UI proxy (B-149): `src/async_ui.rs` adds a cloneable, `Send` `UiProxy` with bounded task commands (`SetText`/`SetValue`/`SetChecked`/`SetEnabled`/`SetVisible` plus `Progress`/`Finished`/`Failed` lifecycle), operation IDs and cancellation tokens, and `TaskSendError::{Full, Closed}` teardown semantics. `Ui::task_proxy()` creates the channel; the event functions (`wait_event`, `poll_event`, `dispatch_events`, `run_until_closed`) drain commands in FIFO order and surface `UiEvent::Task` notifications before backend events. The `Backend` trait gained an optional `wake_handle` hook — Mock (condvar) and Win32 (`PostThreadMessageW`) implement it so a parked `wait_event` drains promptly; GTK/Cocoa wake hooks are tracked in ASYNC-002. New example pair `gui_background_tasks` / `mock_background_tasks` (39-scenario walkthrough).

### Changed
- Fixed the Windows screenshot pipeline so captures contain nothing but the example window: `scripts/capture_windows_screenshots.ps1` now locates the launched process's own top-level window (never the foreground window), reads DWM extended frame bounds as physical pixels via thread DPI awareness, raises the window before cropping, trims the one-pixel DWM edge artifact, and reports a failure instead of ever saving the desktop or editor. All `docs/screenshots/windows` captures were regenerated.
- `Ui::set_selected_index` now accepts `WidgetKind::ListView`: the shared guard rejected it even though the Mock, GTK, and Win32 backends implement it, which panicked `gui_widget_list_view` on Windows before its window could appear (its screenshot could not be captured). Verified with the Mock test suite and a fresh Win32 capture.
- Win32 `Canvas` now actually paints (B-201): scenes are replayed with GDI in `window_proc`'s `WM_PAINT` (Rect fill/stroke, Line, sized Text, deterministic white background), scene replacement invalidates the surface, resize repaints, the scene is owned through a window property freed on replace/destroy, and scenes containing `Image` primitives are rejected with a typed `UnsupportedWidget("canvas_image")` instead of being silently skipped. The GTK visual-truth cleanups and the capture-based paint-evidence harness are split out as B-202/B-203.
- The example gallery (`docs/example-gallery.md`) now renders a generated per-platform screenshot table for every app, demo, and widget example — Windows (Win32), macOS (Cocoa), and Linux (GTK4) — kept in sync with the captured files by `scripts/update_screenshot_gallery.py`. The generator gained marker-based example-gallery updates (`--example-gallery-out`), example-gallery link verification in `--verify`, and metadata coverage for newly added examples.
- Fixed the `windows-backend` build for windows-rs 0.62 (B-192): the library, examples, tests, and the `-D warnings` clippy lane now compile on Windows again. The fixes cover `GetParent`/`CreateWindowExW` returning `Result<HWND>`, `SetFocus`'s new module and `Option<HWND>` argument, `CallWindowProcW`'s direct `WNDPROC`, and `InvalidateRect`'s plain `bool` parameter.
- Cleared the macOS clippy wall (B-177): `Cargo.toml` declares the upstream `objc` `cargo-clippy` cfg value via `[lints.rust.unexpected_cfgs]`, so the CI `cocoa-macos`/`mock-macos` `-D warnings` lanes pass with no extra flags; the legacy `cocoa`/`objc` stack remains (module-scoped deprecation allow in `macos_cocoa.rs`) pending a future objc2 migration decision.
- Added Mermaid architecture diagrams to the README covering the layered shared model and backend seam, compile-time backend selection, the event lifecycle, and the recommended app structure (shared core with native and headless entry points); removed an orphaned empty `## Build and run` heading.
- Updated DataGrid examples, shared demo support, functional coverage, README/tutorial/reference material, and roadmap/backlog documents to reflect the native implementation and current execution plan.
- Cleaned up unused example/backend code and improved formatting and readability across the Win32 backend and Todo Board example.
- Added dedicated text area examples (`gui_widget_text_area`, `mock_widget_text_area`) while retaining text input examples, and updated scripts/docs references to include both.
- Added dedicated Vulkan canvas examples (`gui_widget_vulkan_canvas`, `mock_widget_vulkan_canvas`) and script coverage.
- Updated README/tutorial/test-plan/user-stories/release-checklist coverage for dialog widgets and behavior.
- Added `docs/widget-expansion-roadmap.md` documenting proposed cross-platform widget types, API/event design, backend mappings, and per-widget example/test expectations before implementation.
- Expanded native/mock runner scripts and README example command lists to include all newly added tier widget examples.

## [0.1.1] - 2026-03-01

### Added
- Widget background color support for all widget types via `Color`, `WidgetSpec::with_background_color`, and `Ui::set_background_color`.
- Widget positioning support via `WidgetSpec::with_position` and `Ui::set_position`.
- New data widgets: `DataList` and `DataGrid`.
- Data widget APIs: `Ui::set_data_list_items`, `Ui::set_data_grid_rows`.
- Clipboard APIs for data widgets: `Ui::copy_to_clipboard`, `Ui::paste_from_clipboard`.
- Menu item shortcut API: `Ui::add_menu_item_with_shortcut` with backend support.
- New native examples:
  - `gui_widget_background_colors`
  - `gui_widget_data_list`
  - `gui_widget_data_grid`
- New mock examples:
  - `mock_widget_data_list`
  - `mock_widget_data_grid`
- Additional tests for positioning, data widgets, clipboard, and menu shortcuts.

### Changed
- `gui_calculator` layout and styling refined to better match the target UI, with additional key actions (`Undo`, `%`, `x²`, `√`, parentheses support).
- Example runner scripts updated to include new native and mock data widget examples.
- Documentation expanded and normalized for menu shortcuts, data widgets, clipboard behavior, and smoke-test coverage.

## [0.1.0]

### Added
- Initial cross-platform native GUI abstraction release.
