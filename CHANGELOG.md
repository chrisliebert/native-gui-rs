# Changelog

All notable changes to this project are documented in this file.

The format is based on Keep a Changelog.

## [Unreleased]

### Added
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

### Changed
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
