# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [1.0.1] - Unreleased

Patch release of `native-gui-win32`. The other crates stay on 1.0.0.

### Fixed
- Win32 top-level windows are created hidden and appear on `show`, so dialogs built at startup no longer flash.
- Win32 honors `WidgetSpec::size` as the client size, including at 96 DPI, and a stale creation `WM_SIZE` no longer reflows the window into that smaller frame.
- `set_text` on a label whose HWND is already destroyed stores the new text and returns success instead of failing the update with a GDI measurement error.
- Win32 keeps sibling widgets in disjoint rectangles after a shrink: a container stays large enough for the controls it still paints, and a horizontal row whose children already overlap is laid out again.
- Win32 single-line `TextInput` controls keep a client height large enough for font ascent, descent, and edit formatting margins without clipping tight fields, and wrapped `Label` controls size to at least their `DrawTextW` (`DT_WORDBREAK | DT_CALCRECT | DT_EDITCONTROL`) height plus descender clearance.

## [1.0.0] - 2026-12-05

First stable release. The 1.0 API is the shared widget model in `native-gui-core`, re-exported by the `native-gui` facade crate.

### Added
- Native backends for Windows (Win32), macOS (Cocoa / AppKit) and Linux (GTK4), plus Web (WebAssembly / DOM), TUI (cell grid) and a headless `Mock` backend for deterministic tests.
- A shared widget API with 30+ core controls, data grids and lists, toolbars, menus, dialogs and pickers, and rich text.
- `VulkanCanvas` (Win32 and GTK4) and `MetalCanvas` (macOS) host surfaces for native GPU rendering beside ordinary controls.
- High-DPI support on every backend: logical-pixel layout, DPI-aware fonts and stock icons, and live scale changes on Windows.
- `Routes` for mapping user actions to messages, bindings for reactive state, and an in-process `e2e` driver.
- Visual GUI Builder with Rust source and runnable-project export.
- 81 runnable `gui_*` examples, most with a headless `mock_*` twin, and a screenshot gallery for every lane.
- `PropertyGrid` inspector (`property-grid` feature): `Ui::create_property_grid` shows a typed `PropertyModel` as rows of native editors grouped by category, with `PropertyChanged`, `PropertyChanging` (optional veto), `PropertyEditRejected`, and `PropertySelected` events. Examples: `gui_widget_property_grid` and `mock_widget_property_grid`.
- `StyledText` editor (`styled-text` feature): `Ui::create_styled_text` shows a `StyledDocument` in a native rich text control, with Rust, JSON and custom lexers, an undo history with a save point, find and replace, indentation, line markers and range indicators, and `StyledTextModified` and `StyledTextSavePointChanged` events. On Win32, typing in a `RichText` now reports `TextChanged` and restyled text repaints straight away; on macOS, text outside any run keeps the system text color instead of picking up the first run's color. Examples: `gui_widget_styled_text` and `mock_widget_styled_text`.
- `WebView` (`webview` feature, off by default): `Ui::create_webview` hosts the system browser engine (WebView2 on Windows, `WKWebView` on macOS, WebKitGTK 6.0 on Linux) in a native container, with URL and HTML loads, back, forward, reload and stop, script evaluation, a `window.nativeGui` message bridge, and a navigation policy that refuses unlisted URLs and new windows. A missing WebView2 Runtime is reported with install guidance. Examples: `gui_widget_webview` and `mock_widget_webview`.
- The PropertyGrid, StyledText and WebView examples have a menu bar and an art-provider toolbar wired to the widget's own operations, and all three are in the screenshot gallery.
- Win32 menu shortcuts accept arrow, Home, End, Page Up, Page Down, Insert and Backspace keys (for example `Alt+Left`).

### Changed (Breaking Relative to 0.1.x)
- `gtk-backend` no longer enables `e2e` (and through it the Mock backend). A crate that uses `native_gui::e2e` or Mock types with only `gtk-backend` must add `e2e` (or `mock`) explicitly. `tui-backend` is unchanged.
- `Routes::on(id, msg)` now fires only for user actions, as defined by `UiEvent::is_action()`: clicks, activation, Enter, toggles, selection, value and date changes, and tool, link and menu acceptance. It no longer fires for focus, key, pointer or text-edit notifications, so a focused Quit button no longer quits and one click gives one message. Use the new `Routes::on_any` for the old every-event behaviour.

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
