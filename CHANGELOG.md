# Changelog

All notable changes to this project are documented in this file.

The format is based on Keep a Changelog.

## [Unreleased]

### Added
- New `TextArea` widget kind for multiline text input across mock, GTK, and Win32 backends.
- New `VulkanCanvas` widget kind for a native drawable host surface across mock, GTK, and Win32 backends.

### Changed
- Added dedicated text area examples (`gui_widget_text_area`, `mock_widget_text_area`) while retaining text input examples, and updated scripts/docs references to include both.
- Added dedicated Vulkan canvas examples (`gui_widget_vulkan_canvas`, `mock_widget_vulkan_canvas`) and script coverage.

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
