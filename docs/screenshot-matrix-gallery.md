# Cross-Platform Screenshot Matrix Gallery

This document is the canonical visual comparison matrix for `native-gui-rs` across all 5 target platform backends:
- **Windows**: Native Win32 Controls (`windows-backend`)
- **macOS**: Native Cocoa AppKit (`cocoa-backend`, in development)
- **Linux**: GTK4 (`gtk-backend`, reference implementation)
- **Android**: Android View Hierarchy (`android-backend`, planned in 5-year mobile roadmap)
- **iOS**: UIKit Scene Hierarchy (`ios-backend`, planned in 5-year mobile roadmap)

Capturing screenshots across multiple operating systems is an ongoing initiative. As platform backends achieve parity and test harnesses come online, screenshots are captured and embedded into this single comparative matrix.

## Platform Coverage Overview

| Platform | Target Backend | Status | Screenshots Captured | Completion |
|---|---|---|---|---|
| **Windows** | Win32 | Live / In-Progress | 49 / 50 | 98.0% |
| **macOS** | Cocoa | In Development | 0 / 50 | 0.0% |
| **Linux** | GTK4 | Live Reference | 26 / 50 | 52.0% |
| **Android** | Android View | Planned (v2 Mobile) | 0 / 50 | 0.0% |
| **iOS** | UIKit | Planned (v2 Mobile) | 0 / 50 | 0.0% |

## Application Examples Matrix

Full-fledged native desktop applications built on top of `native-gui-rs`, exercising complex multi-widget state, menus, dialogs, and event flows.

| Example / Feature | Description | Windows (Win32) | macOS (Cocoa) | Linux (GTK4) | Android (View) | iOS (UIKit) |
|---|---|---|---|---|---|---|
| [Calculator](example-gallery.md#app-style-applications)<br/>`gui_calculator` | Arithmetic and scientific calculation engine with button grid layout, memory registers, keyboard input, and transient status display. | [![Calculator Windows](screenshots/windows/apps/gui_calculator.png)](screenshots/windows/apps/gui_calculator.png) | *In Development (Cocoa)* | *Pending Capture (GTK4)* | *Planned (Android View)* | *Planned (UIKit)* |
| [Controls Lab](example-gallery.md#app-style-applications)<br/>`gui_controls_lab` | Searchable, categorized browser of the shared widget set with a live preview, inspector controls, a reset action, and an event log. | [![Controls Lab Windows](screenshots/windows/apps/gui_controls_lab.png)](screenshots/windows/apps/gui_controls_lab.png) | *In Development (Cocoa)* | *Pending Capture (GTK4)* | *Planned (Android View)* | *Planned (UIKit)* |
| [File Manager](prd-file-manager.md)<br/>`gui_file_manager` | Dual-pane desktop file browser with folder navigation tree, path breadcrumbs, file operations, and bookmark bar. | [![File Manager Windows](screenshots/windows/apps/gui_file_manager.png)](screenshots/windows/apps/gui_file_manager.png) | *In Development (Cocoa)* | *Pending Capture (GTK4)* | *Planned (Android View)* | *Planned (UIKit)* |
| [Notepad](example-gallery.md#app-style-applications)<br/>`gui_notepad` | Native text editor with New/Open/Save flows, dirty document tracking, clipboard integration, and status indicators. | [![Notepad Windows](screenshots/windows/apps/gui_notepad.png)](screenshots/windows/apps/gui_notepad.png) | *In Development (Cocoa)* | *Pending Capture (GTK4)* | *Planned (Android View)* | *Planned (UIKit)* |
| [Paint](prd-paint-app.md)<br/>`gui_paint` | MS Paint-style raster editor: tool palette, brush size, color swatches, a retained drawing surface with undo/redo, Save/Save As flows, and the unsaved-changes close guard. | [![Paint Windows](screenshots/windows/apps/gui_paint.png)](screenshots/windows/apps/gui_paint.png) | *In Development (Cocoa)* | *Pending Capture (GTK4)* | *Planned (Android View)* | *Planned (UIKit)* |
| [Preferences](example-gallery.md#app-style-applications)<br/>`gui_preferences` | Tabbed settings dialog with a collapsible advanced section, defaults/reset/revert, per-field validation, dirty tracking, and versioned persistence. | [![Preferences Windows](screenshots/windows/apps/gui_preferences.png)](screenshots/windows/apps/gui_preferences.png) | *In Development (Cocoa)* | *Pending Capture (GTK4)* | *Planned (Android View)* | *Planned (UIKit)* |
| [TODO Board](example-gallery.md#app-style-applications)<br/>`gui_todo_board` | Multi-column Kanban board with task management, persistent state, custom menus, and dynamic layout. | [![TODO Board Windows](screenshots/windows/apps/gui_todo_board.png)](screenshots/windows/apps/gui_todo_board.png) | *In Development (Cocoa)* | *Pending Capture (GTK4)* | *Planned (Android View)* | *Planned (UIKit)* |
| [WYSIWYG Designer](wysiwyg-editor-design.md)<br/>`gui_wysiwyg_editor` | Visual UI designer built directly on native-gui-rs with canvas hit-testing, drag-and-drop placement, property inspector, and JSON serialization. | [![WYSIWYG Designer Windows](screenshots/windows/apps/gui_wysiwyg_editor.png)](screenshots/windows/apps/gui_wysiwyg_editor.png) | *In Development (Cocoa)* | *Pending Capture (GTK4)* | *Planned (Android View)* | *Planned (UIKit)* |

## Demonstrations & Composite Patterns Matrix

Targeted demonstration applications showcasing architectural capabilities such as declarative trees, event dispatching, menus, and custom renderers.

| Example / Feature | Description | Windows (Win32) | macOS (Cocoa) | Linux (GTK4) | Android (View) | iOS (UIKit) |
|---|---|---|---|---|---|---|
| [Accessibility Inspector](widget-reference.md#accessibility-metadata)<br/>`gui_access` | Accessible names, portable roles, and live state on real controls, with an inspector readout of the shared model the native accessibility bridges serve. | [![Accessibility Inspector Windows](screenshots/windows/widgets/gui_access.png)](screenshots/windows/widgets/gui_access.png) | *In Development (Cocoa)* | *Pending Capture (GTK4)* | *Planned (Android View)* | *Planned (UIKit)* |
| [Stock Art Provider](widget-reference.md#stock-art-and-icon-provider-cap-004d)<br/>`gui_artprov` | Role-based stock icons resolved per DPI variant (small/large) and theme mode (light/dark), plus the lane's native system-art tier with typed `UnsupportedCapability` gaps. | [![Stock Art Provider Windows](screenshots/windows/widgets/gui_artprov.png)](screenshots/windows/widgets/gui_artprov.png) | *In Development (Cocoa)* | *Pending Capture (GTK4)* | *Planned (Android View)* | *Planned (UIKit)* |
| [Background Tasks](example-gallery.md#application-and-api-demonstrations)<br/>`gui_background_tasks` | Worker-thread jobs reporting typed progress through a `UiProxy`, drained by the UI thread's event loop with cooperative cancellation. | [![Background Tasks Windows](screenshots/windows/widgets/gui_background_tasks.png)](screenshots/windows/widgets/gui_background_tasks.png) | *In Development (Cocoa)* | *Pending Capture (GTK4)* | *Planned (Android View)* | *Planned (UIKit)* |
| [Declarative UI Demo](example-gallery.md#application-and-api-demonstrations)<br/>`gui_declarative_demo` | Declarative macro and tree construction syntax showcasing reactive state bindings and clean UI hierarchies. | [![Declarative UI Demo Windows](screenshots/windows/widgets/gui_declarative_demo.png)](screenshots/windows/widgets/gui_declarative_demo.png) | *In Development (Cocoa)* | *Pending Capture (GTK4)* | *Planned (Android View)* | *Planned (UIKit)* |
| [Event Dispatch & Layout](example-gallery.md#application-and-api-demonstrations)<br/>`gui_event_dispatch` | Demonstration of manual event loop polling, custom event emission, resize notifications, and layout recomputation. | [![Event Dispatch & Layout Windows](screenshots/windows/widgets/gui_event_dispatch.png)](screenshots/windows/widgets/gui_event_dispatch.png) | *In Development (Cocoa)* | *Pending Capture (GTK4)* | *Planned (Android View)* | *Planned (UIKit)* |
| [Keyboard & IME](widget-reference.md#keyboard-char-ime-and-accelerator-precedence)<br/>`gui_keyboard` | Live keyboard/IME event stream: `KeyDown` -> `Char` -> `KeyUp` ordering, `CompositionChanged` preedits, and commits with contract guards. | [![Keyboard & IME Windows](screenshots/windows/widgets/gui_keyboard.png)](screenshots/windows/widgets/gui_keyboard.png) | *In Development (Cocoa)* | *Pending Capture (GTK4)* | *Planned (Android View)* | *Planned (UIKit)* |
| [Native Menus & Shortcuts](example-gallery.md#application-and-api-demonstrations)<br/>`gui_menu_example` | Top-level application menu bars, cascading submenus, checkable items, accelerators, and event callbacks. | [![Native Menus & Shortcuts Windows](screenshots/windows/widgets/gui_menu_example.png)](screenshots/windows/widgets/gui_menu_example.png) | *In Development (Cocoa)* | *Pending Capture (GTK4)* | *Planned (Android View)* | *Planned (UIKit)* |
| [Multi-Widget Baseline](example-gallery.md#application-and-api-demonstrations)<br/>`gui_multi_widget` | Composite window demonstrating multiple core controls assembled in one responsive native layout. | [![Multi-Widget Baseline Windows](screenshots/windows/widgets/gui_multi_widget.png)](screenshots/windows/widgets/gui_multi_widget.png) | *In Development (Cocoa)* | *Pending Capture (GTK4)* | *Planned (Android View)* | *Planned (UIKit)* |
| [Photo Gallery](widget-reference.md)<br/>`gui_photo_gallery` | Example demonstration. | *Pending Capture (Win32)* | *In Development (Cocoa)* | *Pending Capture (GTK4)* | *Planned (Android View)* | *Planned (UIKit)* |
| [Spin Control Pattern](example-gallery.md#application-and-api-demonstrations)<br/>`gui_spin_control` | Composite speed and numeric controller combining checkboxes, sliders, and spin boxes with bidirectional data flow. | [![Spin Control Pattern Windows](screenshots/windows/widgets/gui_spin_control.png)](screenshots/windows/widgets/gui_spin_control.png) | *In Development (Cocoa)* | *Pending Capture (GTK4)* | *Planned (Android View)* | *Planned (UIKit)* |
| [Tab Order](widget-reference.md#focus-and-tab-order)<br/>`gui_taborder` | Focus traversal over a small form: creation-order tabbing that skips disabled widgets, non-focusable kinds, and `set_focusable(false)` overrides. | [![Tab Order Windows](screenshots/windows/widgets/gui_taborder.png)](screenshots/windows/widgets/gui_taborder.png) | *In Development (Cocoa)* | *Pending Capture (GTK4)* | *Planned (Android View)* | *Planned (UIKit)* |
| [Vulkan Paint Surface](example-gallery.md#application-and-api-demonstrations)<br/>`gui_vulkan_paint` | High-performance GPU rendering canvas embedding Vulkan graphics commands within a standard native window frame. | [![Vulkan Paint Surface Windows](screenshots/windows/widgets/gui_vulkan_paint.png)](screenshots/windows/widgets/gui_vulkan_paint.png) | *In Development (Cocoa)* | *Pending Capture (GTK4)* | *Planned (Android View)* | *Planned (UIKit)* |

## Core Widget Matrix

Isolated visual tests for each primitive `WidgetKind` control supported by the shared cross-platform API.

| Example / Feature | Description | Windows (Win32) | macOS (Cocoa) | Linux (GTK4) | Android (View) | iOS (UIKit) |
|---|---|---|---|---|---|---|
| [AlertDialog](widget-reference.md#alertdialog)<br/>`gui_widget_alert_dialog` | Modal message alert dialog for Information, Warning, Error, and Confirmation prompts. | [![AlertDialog Windows](screenshots/windows/widgets/gui_widget_alert_dialog.png)](screenshots/windows/widgets/gui_widget_alert_dialog.png) | *In Development (Cocoa)* | *Pending Capture (GTK4)* | *Planned (Android View)* | *Planned (UIKit)* |
| [Background Colors](widget-reference.md#container)<br/>`gui_widget_background_colors` | Dynamic background color customization and container color theming. | [![Background Colors Windows](screenshots/windows/widgets/gui_widget_background_colors.png)](screenshots/windows/widgets/gui_widget_background_colors.png) | *In Development (Cocoa)* | [![Background Colors Linux](screenshots/linux/widgets/gui_widget_background_colors.png)](screenshots/linux/widgets/gui_widget_background_colors.png) | *Planned (Android View)* | *Planned (UIKit)* |
| [Button](widget-reference.md#button)<br/>`gui_widget_button` | Standard clickable push button control with active, hover, focused, and disabled states. | [![Button Windows](screenshots/windows/widgets/gui_widget_button.png)](screenshots/windows/widgets/gui_widget_button.png) | *In Development (Cocoa)* | [![Button Linux](screenshots/linux/widgets/gui_widget_button.png)](screenshots/linux/widgets/gui_widget_button.png) | *Planned (Android View)* | *Planned (UIKit)* |
| [Checkbox](widget-reference.md#checkbox)<br/>`gui_widget_checkbox` | Two-state boolean toggle checkbox with customizable label and change notifications. | [![Checkbox Windows](screenshots/windows/widgets/gui_widget_checkbox.png)](screenshots/windows/widgets/gui_widget_checkbox.png) | *In Development (Cocoa)* | [![Checkbox Linux](screenshots/linux/widgets/gui_widget_checkbox.png)](screenshots/linux/widgets/gui_widget_checkbox.png) | *Planned (Android View)* | *Planned (UIKit)* |
| [ComboBox](widget-reference.md#combobox)<br/>`gui_widget_combo_box` | Dropdown selection control presenting a pop-up list of choices. | [![ComboBox Windows](screenshots/windows/widgets/gui_widget_combo_box.png)](screenshots/windows/widgets/gui_widget_combo_box.png) | *In Development (Cocoa)* | [![ComboBox Linux](screenshots/linux/widgets/gui_widget_combo_box.png)](screenshots/linux/widgets/gui_widget_combo_box.png) | *Planned (Android View)* | *Planned (UIKit)* |
| [Container](widget-reference.md#container)<br/>`gui_widget_container` | Flexible layout container organizing child controls with automatic spacing and alignment. | [![Container Windows](screenshots/windows/widgets/gui_widget_container.png)](screenshots/windows/widgets/gui_widget_container.png) | *In Development (Cocoa)* | [![Container Linux](screenshots/linux/widgets/gui_widget_container.png)](screenshots/linux/widgets/gui_widget_container.png) | *Planned (Android View)* | *Planned (UIKit)* |
| [Container Directions](widget-reference.md#container)<br/>`gui_widget_container_directions` | Demonstration of vertical, horizontal, and nested layout directions for structured composition. | [![Container Directions Windows](screenshots/windows/widgets/gui_widget_container_directions.png)](screenshots/windows/widgets/gui_widget_container_directions.png) | *In Development (Cocoa)* | [![Container Directions Linux](screenshots/linux/widgets/gui_widget_container_directions.png)](screenshots/linux/widgets/gui_widget_container_directions.png) | *Planned (Android View)* | *Planned (UIKit)* |
| [Scrollable Container](widget-reference.md#container)<br/>`gui_widget_container_scroll` | Viewport container with automatic horizontal and vertical scrollbars for overflow content. | [![Scrollable Container Windows](screenshots/windows/widgets/gui_widget_container_scroll.png)](screenshots/windows/widgets/gui_widget_container_scroll.png) | *In Development (Cocoa)* | [![Scrollable Container Linux](screenshots/linux/widgets/gui_widget_container_scroll.png)](screenshots/linux/widgets/gui_widget_container_scroll.png) | *Planned (Android View)* | *Planned (UIKit)* |
| [DataGrid](widget-reference.md#datagrid)<br/>`gui_widget_data_grid` | Multi-column tabular grid with column sorting, cell rendering, and selection models. | [![DataGrid Windows](screenshots/windows/widgets/gui_widget_data_grid.png)](screenshots/windows/widgets/gui_widget_data_grid.png) | *In Development (Cocoa)* | [![DataGrid Linux](screenshots/linux/widgets/gui_widget_data_grid.png)](screenshots/linux/widgets/gui_widget_data_grid.png) | *Planned (Android View)* | *Planned (UIKit)* |
| [DataList](widget-reference.md#datalist)<br/>`gui_widget_data_list` | High-performance structured item list supporting large item counts and fast filtering. | [![DataList Windows](screenshots/windows/widgets/gui_widget_data_list.png)](screenshots/windows/widgets/gui_widget_data_list.png) | *In Development (Cocoa)* | [![DataList Linux](screenshots/linux/widgets/gui_widget_data_list.png)](screenshots/linux/widgets/gui_widget_data_list.png) | *Planned (Android View)* | *Planned (UIKit)* |
| [DatePicker](widget-reference.md#datepicker)<br/>`gui_widget_date_picker` | Native calendar and date selection control adhering to host OS date conventions. | [![DatePicker Windows](screenshots/windows/widgets/gui_widget_date_picker.png)](screenshots/windows/widgets/gui_widget_date_picker.png) | *In Development (Cocoa)* | [![DatePicker Linux](screenshots/linux/widgets/gui_widget_date_picker.png)](screenshots/linux/widgets/gui_widget_date_picker.png) | *Planned (Android View)* | *Planned (UIKit)* |
| [FileChooserDialog](widget-reference.md#filechooserdialog)<br/>`gui_widget_file_chooser_dialog` | Native file open/save dialog integrating with OS file system pickers. | [![FileChooserDialog Windows](screenshots/windows/widgets/gui_widget_file_chooser_dialog.png)](screenshots/windows/widgets/gui_widget_file_chooser_dialog.png) | *In Development (Cocoa)* | [![FileChooserDialog Linux](screenshots/linux/widgets/gui_widget_file_chooser_dialog.png)](screenshots/linux/widgets/gui_widget_file_chooser_dialog.png) | *Planned (Android View)* | *Planned (UIKit)* |
| [GroupBox](widget-reference.md#groupbox)<br/>`gui_widget_group_box` | Titled visual container border grouping logically related controls together. | [![GroupBox Windows](screenshots/windows/widgets/gui_widget_group_box.png)](screenshots/windows/widgets/gui_widget_group_box.png) | *In Development (Cocoa)* | [![GroupBox Linux](screenshots/linux/widgets/gui_widget_group_box.png)](screenshots/linux/widgets/gui_widget_group_box.png) | *Planned (Android View)* | *Planned (UIKit)* |
| [Image](widget-reference.md#image)<br/>`gui_widget_image` | Raster image display widget supporting PNG, JPEG, and bitmap assets. | [![Image Windows](screenshots/windows/widgets/gui_widget_image.png)](screenshots/windows/widgets/gui_widget_image.png) | *In Development (Cocoa)* | [![Image Linux](screenshots/linux/widgets/gui_widget_image.png)](screenshots/linux/widgets/gui_widget_image.png) | *Planned (Android View)* | *Planned (UIKit)* |
| [Label](widget-reference.md#label)<br/>`gui_widget_label` | Static text display control supporting typography, truncation, and alignment. | [![Label Windows](screenshots/windows/widgets/gui_widget_label.png)](screenshots/windows/widgets/gui_widget_label.png) | *In Development (Cocoa)* | [![Label Linux](screenshots/linux/widgets/gui_widget_label.png)](screenshots/linux/widgets/gui_widget_label.png) | *Planned (Android View)* | *Planned (UIKit)* |
| [LinkLabel](widget-reference.md#linklabel)<br/>`gui_widget_link_label` | Hyperlink-styled interactive label triggering URL opening or custom click events. | [![LinkLabel Windows](screenshots/windows/widgets/gui_widget_link_label.png)](screenshots/windows/widgets/gui_widget_link_label.png) | *In Development (Cocoa)* | [![LinkLabel Linux](screenshots/linux/widgets/gui_widget_link_label.png)](screenshots/linux/widgets/gui_widget_link_label.png) | *Planned (Android View)* | *Planned (UIKit)* |
| [ListView](widget-reference.md#listview)<br/>`gui_widget_list_view` | Selectable single-column or multi-column item list with keyboard navigation and index selection. | [![ListView Windows](screenshots/windows/widgets/gui_widget_list_view.png)](screenshots/windows/widgets/gui_widget_list_view.png) | *In Development (Cocoa)* | *Pending Capture (GTK4)* | *Planned (Android View)* | *Planned (UIKit)* |
| [ProgressBar](widget-reference.md#progressbar)<br/>`gui_widget_progress_bar` | Determinate or indeterminate progress indicator representing task completion. | [![ProgressBar Windows](screenshots/windows/widgets/gui_widget_progress_bar.png)](screenshots/windows/widgets/gui_widget_progress_bar.png) | *In Development (Cocoa)* | [![ProgressBar Linux](screenshots/linux/widgets/gui_widget_progress_bar.png)](screenshots/linux/widgets/gui_widget_progress_bar.png) | *Planned (Android View)* | *Planned (UIKit)* |
| [RadioButton](widget-reference.md#radiobutton)<br/>`gui_widget_radio_button` | Mutually exclusive group selection options with keyboard and focus navigation. | [![RadioButton Windows](screenshots/windows/widgets/gui_widget_radio_button.png)](screenshots/windows/widgets/gui_widget_radio_button.png) | *In Development (Cocoa)* | [![RadioButton Linux](screenshots/linux/widgets/gui_widget_radio_button.png)](screenshots/linux/widgets/gui_widget_radio_button.png) | *Planned (Android View)* | *Planned (UIKit)* |
| [Separator](widget-reference.md#separator)<br/>`gui_widget_separator` | Horizontal or vertical visual dividing rule for structuring grouped UI elements. | [![Separator Windows](screenshots/windows/widgets/gui_widget_separator.png)](screenshots/windows/widgets/gui_widget_separator.png) | *In Development (Cocoa)* | [![Separator Linux](screenshots/linux/widgets/gui_widget_separator.png)](screenshots/linux/widgets/gui_widget_separator.png) | *Planned (Android View)* | *Planned (UIKit)* |
| [Slider](widget-reference.md#slider)<br/>`gui_widget_slider` | Continuous or stepped numeric range selector with thumb dragging and keyboard adjustments. | [![Slider Windows](screenshots/windows/widgets/gui_widget_slider.png)](screenshots/windows/widgets/gui_widget_slider.png) | *In Development (Cocoa)* | [![Slider Linux](screenshots/linux/widgets/gui_widget_slider.png)](screenshots/linux/widgets/gui_widget_slider.png) | *Planned (Android View)* | *Planned (UIKit)* |
| [SpinBox](widget-reference.md#spinbox)<br/>`gui_widget_spin_box` | Numeric input box with increment/decrement stepper buttons and range constraints. | [![SpinBox Windows](screenshots/windows/widgets/gui_widget_spin_box.png)](screenshots/windows/widgets/gui_widget_spin_box.png) | *In Development (Cocoa)* | [![SpinBox Linux](screenshots/linux/widgets/gui_widget_spin_box.png)](screenshots/linux/widgets/gui_widget_spin_box.png) | *Planned (Android View)* | *Planned (UIKit)* |
| [SplitPane](widget-reference.md#splitpane)<br/>`gui_widget_split_pane` | Adjustable split layout container with draggable divider bar between adjacent views. | [![SplitPane Windows](screenshots/windows/widgets/gui_widget_split_pane.png)](screenshots/windows/widgets/gui_widget_split_pane.png) | *In Development (Cocoa)* | [![SplitPane Linux](screenshots/linux/widgets/gui_widget_split_pane.png)](screenshots/linux/widgets/gui_widget_split_pane.png) | *Planned (Android View)* | *Planned (UIKit)* |
| [Tabs](widget-reference.md#tabs)<br/>`gui_widget_tabs` | Multi-page tabbed container switching between distinct content views. | [![Tabs Windows](screenshots/windows/widgets/gui_widget_tabs.png)](screenshots/windows/widgets/gui_widget_tabs.png) | *In Development (Cocoa)* | [![Tabs Linux](screenshots/linux/widgets/gui_widget_tabs.png)](screenshots/linux/widgets/gui_widget_tabs.png) | *Planned (Android View)* | *Planned (UIKit)* |
| [TextArea](widget-reference.md#textarea)<br/>`gui_widget_text_area` | Multiline scrollable text editor supporting word wrapping and cursor navigation. | [![TextArea Windows](screenshots/windows/widgets/gui_widget_text_area.png)](screenshots/windows/widgets/gui_widget_text_area.png) | *In Development (Cocoa)* | [![TextArea Linux](screenshots/linux/widgets/gui_widget_text_area.png)](screenshots/linux/widgets/gui_widget_text_area.png) | *Planned (Android View)* | *Planned (UIKit)* |
| [TextInput](widget-reference.md#textinput)<br/>`gui_widget_text_input` | Single-line editable text field with placeholder, selection, and change hooks. | [![TextInput Windows](screenshots/windows/widgets/gui_widget_text_input.png)](screenshots/windows/widgets/gui_widget_text_input.png) | *In Development (Cocoa)* | [![TextInput Linux](screenshots/linux/widgets/gui_widget_text_input.png)](screenshots/linux/widgets/gui_widget_text_input.png) | *Planned (Android View)* | *Planned (UIKit)* |
| [Theme](widget-reference.md#theme-tokens)<br/>`gui_widget_theme` | Resolved theme tokens applied to native controls: dark/light mode switching, typography, and per-widget overrides. | [![Theme Windows](screenshots/windows/widgets/gui_widget_theme.png)](screenshots/windows/widgets/gui_widget_theme.png) | *In Development (Cocoa)* | *Pending Capture (GTK4)* | *Planned (Android View)* | *Planned (UIKit)* |
| [TreeView](widget-reference.md#treeview)<br/>`gui_widget_tree_view` | Hierarchical tree structure with expandable nodes, nested levels, and selection tracking. | [![TreeView Windows](screenshots/windows/widgets/gui_widget_tree_view.png)](screenshots/windows/widgets/gui_widget_tree_view.png) | *In Development (Cocoa)* | [![TreeView Linux](screenshots/linux/widgets/gui_widget_tree_view.png)](screenshots/linux/widgets/gui_widget_tree_view.png) | *Planned (Android View)* | *Planned (UIKit)* |
| [VulkanCanvas](widget-reference.md#vulkancanvas)<br/>`gui_widget_vulkan_canvas` | Embedded Vulkan rendering target integrated seamlessly into the native widget tree. | [![VulkanCanvas Windows](screenshots/windows/widgets/gui_widget_vulkan_canvas.png)](screenshots/windows/widgets/gui_widget_vulkan_canvas.png) | *In Development (Cocoa)* | *Pending Capture (GTK4)* | *Planned (Android View)* | *Planned (UIKit)* |
| [Window](widget-reference.md#window)<br/>`gui_widget_window` | Top-level native desktop and dialog window frame with title bar, window controls, and lifecycle events. | [![Window Windows](screenshots/windows/widgets/gui_widget_window.png)](screenshots/windows/widgets/gui_widget_window.png) | *In Development (Cocoa)* | [![Window Linux](screenshots/linux/widgets/gui_widget_window.png)](screenshots/linux/widgets/gui_widget_window.png) | *Planned (Android View)* | *Planned (UIKit)* |

## Automated Screenshot Capture & Maintenance

### Capture Commands by Platform

#### Windows (Win32)
To capture screenshots for Windows examples on a Windows host:
```powershell
# Capture all widgets and applications with auto-cropping:
powershell -ExecutionPolicy Bypass -File .\scripts\capture_windows_screenshots.ps1

# Or capture a specific category/example:
powershell -ExecutionPolicy Bypass -File .\scripts\capture_windows_screenshots.ps1 -Category Apps
powershell -ExecutionPolicy Bypass -File .\scripts\capture_windows_screenshots.ps1 -Example gui_todo_board
```

#### Linux (GTK4)
To capture screenshots using headless Xvfb on Linux or in CI:
```bash
./scripts/capture_gui_widget_screenshots.sh
# Or capture full suite:
./scripts/capture_linux_screenshots.sh
```

#### macOS (Cocoa)
When developing on macOS:
```bash
./scripts/capture_macos_screenshots.sh
```

### Updating the Matrix Gallery and Manifest
Whenever new screenshots are captured or new examples are added, update the manifest and gallery with:
```bash
python3 scripts/update_screenshot_gallery.py
```

To verify all references and check for broken links in CI:
```bash
python3 scripts/update_screenshot_gallery.py --verify
```

---
*Generated automatically by `scripts/update_screenshot_gallery.py` on 2026-09-14T06:03:15.023901+00:00 UTC.*
