# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

These changes are for the 1.0.0 release, which has not been published yet. It will get a version heading and date when it ships.

First stable release. The 1.0 API is the shared widget model in `native-gui-core`, re-exported by the `native-gui` facade crate.

### Added
- Native backends for Windows (Win32), macOS (Cocoa / AppKit) and Linux (GTK4), plus Web (WebAssembly / DOM), TUI (cell grid) and a headless `Mock` backend for deterministic tests.
- A shared widget API with 30+ core controls, data grids and lists, toolbars, menus, dialogs and pickers, and rich text.
- `VulkanCanvas` (Win32 and GTK4) and `MetalCanvas` (macOS) host surfaces for native GPU rendering beside ordinary controls.
- High-DPI support on every backend: logical-pixel layout, DPI-aware fonts and stock icons, and live scale changes on Windows.
- `Routes` for mapping user actions to messages, bindings for reactive state, and an in-process `e2e` driver.
- Visual GUI Builder with Rust source and runnable-project export.
- 75+ runnable `gui_*` examples with `mock_*` twins, and a screenshot gallery for every lane.

### Changed (breaking relative to 0.1.x)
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
