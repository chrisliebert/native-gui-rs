# Appendix A — Widget Quick Reference

One table for the whole vocabulary at the tracked version (`Native GUI 1.0.0`).
For full per-widget detail, use the
[visual Widget Reference](../../docs/reference/widget-reference.md), with its
task-oriented chooser, native previews, composition diagrams, and runnable-example
links. For design intent, see the
[widget expansion roadmap](../../docs/roadmaps/widget-expansion-roadmap.md).

**Reading the columns.** *Key setters* lists the `Ui::set_*` calls that apply to the
kind (all setters guard their kind — Chapter 5). *Key events* names the `UiEvent`
variants the widget produces (catalog: Appendix B). *Native anchors* name the
representative control per lane; exact mappings live in Chapters 18–21.

| Kind | Purpose | Key setters | Key events | Native anchors (Win32 / GTK4 / Cocoa) |
|---|---|---|---|---|
| `Window` | Top-level container presented with `show` | `set_size`, `set_background_color`, `set_close_guard` | `WindowResized`, `WindowClosed`, `CloseRequested` (guarded) | custom class / `ApplicationWindow` / `NSWindow` |
| `Container` | Layout group; vertical by default | `set_container_direction`, `set_container_scroll` | — | custom class / `Box`+`ScrolledWindow` / `NSStackView`-class composite |
| `SplitPane` | Two resizable panes | `set_container_direction` (pane split axis; ratio is creation-time via `with_split_ratio`) | — | layout-engine panes (B-354) / `Paned` / `NSSplitView` |
| `Label` | Static text | `set_text`, `set_background_color`, `set_tooltip` | — | `STATIC` / `Label` / `NSTextField` (non-editable) |
| `Button` | Push button | `set_text`, `set_enabled`, `set_icon` (stock art beside the label) | `Clicked` (also via `activate`) | `BUTTON` / `Button` / `NSButton` |
| `Checkbox` | Boolean toggle | `set_checked`, `set_text` | `Toggled` | `BUTTON (BS_AUTOCHECKBOX)` / `CheckButton` / `NSButton` |
| `RadioButton` | Grouped exclusive choice | `set_checked` (grouping is creation-time via `WidgetSpec::with_group_name`) | `Toggled` | `BUTTON (BS_AUTORADIOBUTTON)` / `CheckButton` (radio) / `NSButton` (radio) |
| `Slider` | Continuous value | `set_range`, `set_step`, `set_value` | `ValueChanged` | `msctls_trackbar32` / `Scale` / `NSSlider` |
| `SpinBox` | Numeric stepper | `set_range`, `set_step`, `set_value` | `ValueChanged` | `msctls_updown32`+`EDIT` / `SpinButton` / `NSStepper`+field |
| `ProgressBar` | Task progress | `set_range`, `set_value` | — (ProgressChanged is reserved vocabulary; no backend emitter yet) | `msctls_progress32` / `ProgressBar` / `NSProgressIndicator` |
| `Separator` | Visual divider | (size via `set_size`) | — | `STATIC (SS_ETCHED*)` / `Separator` / `NSBox` |
| `GroupBox` | Labeled frame | `set_text` | — | `BUTTON (BS_GROUPBOX)` / `Frame` / `NSBox` |
| `Tabs` | Page switcher | `set_tab_items`, `set_selected_index` | `SelectionChanged` | `SysTabControl32` / `Notebook` / `NSTabView` |
| `Image`‡ | Bitmap display | `set_image_source`, `set_image_fit`† | `Clicked`, `Activated` | `STATIC (SS_BITMAP)` / `Picture` / `NSImageView` |
| `DatePicker` | Date entry | `set_date_value` | `DateChanged` | `DATETIMEPICK_CLASS` / `MenuButton`+`Calendar` popover / `NSDatePicker` |
| `Calendar` | Calendar-view date selection | `set_calendar_selected_dates`, `set_calendar_bounds`, `set_calendar_first_day_of_week`, `set_calendar_selection_mode` | `CalendarDateSelected`, `CalendarMonthChanged` | `MONTHCAL_CLASS` (`SysMonthCal32`) / `Calendar` / `NSDatePicker` (calendar mode) |
| `LinkLabel` | Hyperlink text | `set_text`, `set_link_url` | `LinkActivated` | `SysLink`-class / `LinkButton` / `NSButton` (link style) |
| `TextInput` | Single-line text | `set_text`, `set_text_selection`, clipboard APIs | `TextChanged`, `TextSubmitted` | `EDIT` (subclassed for Enter) / `Entry` / `NSTextField` |
| `TextArea` | Multi-line text | `set_text`, `set_text_selection`, clipboard APIs | `TextChanged` | `EDIT (ES_MULTILINE)` / `TextView`+`ScrolledWindow` / `NSTextView` |
| `RichText` | Editable text with styled runs and inline images | `set_text`, `set_rich_text_runs`, `set_rich_text_images`, `set_monospace` | `TextChanged`, `FilesDropped`, `UrlsDropped`, `TextDropped` | `RichEdit` / `TextView` (rich tags) / `NSTextView` (attributed string) |
| `ComboBox` | Choice from list | `set_data_list_items`, `set_selected_index` | `SelectionChanged` | `COMBOBOX` / `DropDown` / `NSPopUpButton` |
| `MultiSelect` | Multiple choices from list | `set_data_list_items`, `set_selected_indices` | `MultiSelectionChanged` | `LISTBOX (LBS_MULTIPLESEL)` / `ListBox (SelectionMode::Multiple)` / `NSTableView` |
| `DataList` | Simple list | `set_data_list_items`, `set_selected_index`, `set_selected_indices`, `set_row_drag` | `SelectionChanged`, `MultiSelectionChanged`, `Activated`, `DragStarted`/`Dropped` | `LISTBOX` / `ListBox` / `NSTableView`-class |
| `ListView` | Multi-column list | as `DataList` + `set_list_columns`/`set_list_rows` | as `DataList` | `SysListView32` (`WC_LISTVIEWW`) / `ListBox` (multi-column) / `NSTableView` |
| `TreeView` | Hierarchy (first cut: indented rows) | `set_tree_items`, `set_selected_index`, drag setters | `SelectionChanged`, `Activated`, drag pair | `LISTBOX` / `ListBox` (indented) / outline-view class |
| `DataGrid` | Table with cell features | `set_data_grid_rows`, `set_data_grid_model`, row height/col width, frozen panes, selection | `GridCellClicked`, `GridSelectionChanged`, `GridCellEditingStarted/Finished`, `Activated` | dedicated grid class / custom-painted `DrawingArea` grid / `NSTableView` |
| `Canvas` | Retained scene + raster surface | `set_canvas_scene`, `set_canvas_surface`† | `PointerDown/Move/Up`, `KeyDown/KeyUp` | custom class (GDI) / `DrawingArea` / `NSView` |
| `VulkanCanvas` | GPU host surface on Win32/GTK4; shared capability/degradation policy with Mock fallback simulation; Cocoa returns `UnsupportedCapability("vulkan_surface")` | `set_size`, `draw_demo_cube`, `vulkan_canvas_handle` | pointer/key where supported | custom class / `DrawingArea`+native window / typed `UnsupportedCapability("vulkan_surface")` refusal (CAP-026; [decision](../../docs/decisions/cap-026-gpu-surface-contract.md)) |
| `MetalCanvas` | Native Apple Silicon Metal surface (`CAMetalLayer`); Cocoa implements the `metal_surface` capability, Win32/GTK4 report it unavailable and refuse with `UnsupportedCapability("metal_surface")` | `set_size`, `draw_demo_cube`, `metal_canvas_handle` | pointer/key where supported | typed refusal / typed refusal / `NSView`+`CAMetalLayer`+`MTLDevice` (B-1155; [decision](../../docs/decisions/cap-026-gpu-surface-contract.md)) |
| `FileChooserDialog` | Native file/folder picker | `set_text` (label), `set_file_chooser_mode`†, `set_icon` | `SelectionChanged` (path or cancel) | `GetOpenFileName`-family / `FileDialog` / `NSOpenPanel` |
| `AlertDialog` | Native alert with severity | `set_text`, `set_alert_level` | (none — fire and forget) | `MessageBoxW` / `AlertDialog` / `NSAlert` |
| `ColorDialog` | Portable colour picker (RGBA) | `set_color_dialog_data` (initial colour, custom palette, flags) | `ColorChanged` (live, Cocoa only today), `ColorSelected` (accept/cancel) | `ChooseColorW` / `gtk::ColorDialog` / `NSColorPanel` |
| `FontDialog` | Portable font picker | `set_font_dialog_data` (descriptor, effects, size range) | `FontChanged` (live, clamped; Cocoa only today), `FontSelected` (accept/cancel), `HelpRequested` where supported | `ChooseFontW` / `gtk::FontDialog` / `NSFontPanel` |
| `Toolbar` | Tool strip with stable tool ids, art-provider icons (`IconRole`), and per-tool accessible names (`ToolSpec::accessible_label` / `accessible_name()`) | `set_toolbar_items`, `set_toolbar_orientation`, `update_tool`, `set_tool_state` (silent, radio-exclusive) | `ToolActivated`, `ToolToggled`, `ToolDropdown`, `ToolHovered`, `ToolContext` | `TOOLBARCLASSNAME` + `ILC_COLOR32` icon image list (B-390/B-483) / `Box` composition with `gtk::Image` icons (B-435/B-483) / `NSToolbar` (horizontal only) |

† Capability-guarded setter: lanes without support return
`UnsupportedCapability` (Chapters 17, 22).

‡ Gated behind the `widgets-media` Cargo feature when compiling with
`default-features = false` (B-1023).

## Visual atlas

Captured kinds rendered across the native desktop triad side-by-side
(Windows Win32, macOS Cocoa, and Linux GTK4). The captures are the repository's
own screenshots (the complete per-lane gallery, including experimental Web and TUI lanes, lives in `docs/screenshot-gallery.md`).
ColorDialog and FontDialog open native choosers on Win32, Cocoa, and GTK4 (B-1450); only
Cocoa sends live preview events. VulkanCanvas is supported on Windows and Linux, while macOS provides the native MetalCanvas surface (`B-1155`).

### Layout

| Kind | Windows (Win32) | macOS (Cocoa) | Linux (GTK4) |
|---|---|---|---|
| `Window` | [![Window (Win32)](../../docs/screenshots/windows/widgets/gui_widget_window.png)](../../docs/screenshots/windows/widgets/gui_widget_window.png) | [![Window (Cocoa)](../../docs/screenshots/macos/widgets/gui_widget_window.png)](../../docs/screenshots/macos/widgets/gui_widget_window.png) | [![Window (GTK4)](../../docs/screenshots/linux/widgets/gui_widget_window.png)](../../docs/screenshots/linux/widgets/gui_widget_window.png) |
| `Container` | [![Container (Win32)](../../docs/screenshots/windows/widgets/gui_widget_container.png)](../../docs/screenshots/windows/widgets/gui_widget_container.png) | [![Container (Cocoa)](../../docs/screenshots/macos/widgets/gui_widget_container.png)](../../docs/screenshots/macos/widgets/gui_widget_container.png) | [![Container (GTK4)](../../docs/screenshots/linux/widgets/gui_widget_container.png)](../../docs/screenshots/linux/widgets/gui_widget_container.png) |
| `Separator` | [![Separator (Win32)](../../docs/screenshots/windows/widgets/gui_widget_separator.png)](../../docs/screenshots/windows/widgets/gui_widget_separator.png) | [![Separator (Cocoa)](../../docs/screenshots/macos/widgets/gui_widget_separator.png)](../../docs/screenshots/macos/widgets/gui_widget_separator.png) | [![Separator (GTK4)](../../docs/screenshots/linux/widgets/gui_widget_separator.png)](../../docs/screenshots/linux/widgets/gui_widget_separator.png) |
| `GroupBox` | [![GroupBox (Win32)](../../docs/screenshots/windows/widgets/gui_widget_group_box.png)](../../docs/screenshots/windows/widgets/gui_widget_group_box.png) | [![GroupBox (Cocoa)](../../docs/screenshots/macos/widgets/gui_widget_group_box.png)](../../docs/screenshots/macos/widgets/gui_widget_group_box.png) | [![GroupBox (GTK4)](../../docs/screenshots/linux/widgets/gui_widget_group_box.png)](../../docs/screenshots/linux/widgets/gui_widget_group_box.png) |
| `SplitPane` | [![SplitPane (Win32)](../../docs/screenshots/windows/widgets/gui_widget_split_pane.png)](../../docs/screenshots/windows/widgets/gui_widget_split_pane.png) | [![SplitPane (Cocoa)](../../docs/screenshots/macos/widgets/gui_widget_split_pane.png)](../../docs/screenshots/macos/widgets/gui_widget_split_pane.png) | [![SplitPane (GTK4)](../../docs/screenshots/linux/widgets/gui_widget_split_pane.png)](../../docs/screenshots/linux/widgets/gui_widget_split_pane.png) |
| `Tabs` | [![Tabs (Win32)](../../docs/screenshots/windows/widgets/gui_widget_tabs.png)](../../docs/screenshots/windows/widgets/gui_widget_tabs.png) | [![Tabs (Cocoa)](../../docs/screenshots/macos/widgets/gui_widget_tabs.png)](../../docs/screenshots/macos/widgets/gui_widget_tabs.png) | [![Tabs (GTK4)](../../docs/screenshots/linux/widgets/gui_widget_tabs.png)](../../docs/screenshots/linux/widgets/gui_widget_tabs.png) |
| `Toolbar` | [![Toolbar (Win32)](../../docs/screenshots/windows/widgets/gui_widget_toolbar.png)](../../docs/screenshots/windows/widgets/gui_widget_toolbar.png) | [![Toolbar (Cocoa)](../../docs/screenshots/macos/widgets/gui_widget_toolbar.png)](../../docs/screenshots/macos/widgets/gui_widget_toolbar.png) | [![Toolbar (GTK4)](../../docs/screenshots/linux/widgets/gui_widget_toolbar.png)](../../docs/screenshots/linux/widgets/gui_widget_toolbar.png) |

### Text and choice

| Kind | Windows (Win32) | macOS (Cocoa) | Linux (GTK4) |
|---|---|---|---|
| `Label` | [![Label (Win32)](../../docs/screenshots/windows/widgets/gui_widget_label.png)](../../docs/screenshots/windows/widgets/gui_widget_label.png) | [![Label (Cocoa)](../../docs/screenshots/macos/widgets/gui_widget_label.png)](../../docs/screenshots/macos/widgets/gui_widget_label.png) | [![Label (GTK4)](../../docs/screenshots/linux/widgets/gui_widget_label.png)](../../docs/screenshots/linux/widgets/gui_widget_label.png) |
| `LinkLabel` | [![LinkLabel (Win32)](../../docs/screenshots/windows/widgets/gui_widget_link_label.png)](../../docs/screenshots/windows/widgets/gui_widget_link_label.png) | [![LinkLabel (Cocoa)](../../docs/screenshots/macos/widgets/gui_widget_link_label.png)](../../docs/screenshots/macos/widgets/gui_widget_link_label.png) | [![LinkLabel (GTK4)](../../docs/screenshots/linux/widgets/gui_widget_link_label.png)](../../docs/screenshots/linux/widgets/gui_widget_link_label.png) |
| `Button` | [![Button (Win32)](../../docs/screenshots/windows/widgets/gui_widget_button.png)](../../docs/screenshots/windows/widgets/gui_widget_button.png) | [![Button (Cocoa)](../../docs/screenshots/macos/widgets/gui_widget_button.png)](../../docs/screenshots/macos/widgets/gui_widget_button.png) | [![Button (GTK4)](../../docs/screenshots/linux/widgets/gui_widget_button.png)](../../docs/screenshots/linux/widgets/gui_widget_button.png) |
| `Checkbox` | [![Checkbox (Win32)](../../docs/screenshots/windows/widgets/gui_widget_checkbox.png)](../../docs/screenshots/windows/widgets/gui_widget_checkbox.png) | [![Checkbox (Cocoa)](../../docs/screenshots/macos/widgets/gui_widget_checkbox.png)](../../docs/screenshots/macos/widgets/gui_widget_checkbox.png) | [![Checkbox (GTK4)](../../docs/screenshots/linux/widgets/gui_widget_checkbox.png)](../../docs/screenshots/linux/widgets/gui_widget_checkbox.png) |
| `RadioButton` | [![RadioButton (Win32)](../../docs/screenshots/windows/widgets/gui_widget_radio_button.png)](../../docs/screenshots/windows/widgets/gui_widget_radio_button.png) | [![RadioButton (Cocoa)](../../docs/screenshots/macos/widgets/gui_widget_radio_button.png)](../../docs/screenshots/macos/widgets/gui_widget_radio_button.png) | [![RadioButton (GTK4)](../../docs/screenshots/linux/widgets/gui_widget_radio_button.png)](../../docs/screenshots/linux/widgets/gui_widget_radio_button.png) |

### Input

| Kind | Windows (Win32) | macOS (Cocoa) | Linux (GTK4) |
|---|---|---|---|
| `TextInput` | [![TextInput (Win32)](../../docs/screenshots/windows/widgets/gui_widget_text_input.png)](../../docs/screenshots/windows/widgets/gui_widget_text_input.png) | [![TextInput (Cocoa)](../../docs/screenshots/macos/widgets/gui_widget_text_input.png)](../../docs/screenshots/macos/widgets/gui_widget_text_input.png) | [![TextInput (GTK4)](../../docs/screenshots/linux/widgets/gui_widget_text_input.png)](../../docs/screenshots/linux/widgets/gui_widget_text_input.png) |
| `TextArea` | [![TextArea (Win32)](../../docs/screenshots/windows/widgets/gui_widget_text_area.png)](../../docs/screenshots/windows/widgets/gui_widget_text_area.png) | [![TextArea (Cocoa)](../../docs/screenshots/macos/widgets/gui_widget_text_area.png)](../../docs/screenshots/macos/widgets/gui_widget_text_area.png) | [![TextArea (GTK4)](../../docs/screenshots/linux/widgets/gui_widget_text_area.png)](../../docs/screenshots/linux/widgets/gui_widget_text_area.png) |
| `Slider` | [![Slider (Win32)](../../docs/screenshots/windows/widgets/gui_widget_slider.png)](../../docs/screenshots/windows/widgets/gui_widget_slider.png) | [![Slider (Cocoa)](../../docs/screenshots/macos/widgets/gui_widget_slider.png)](../../docs/screenshots/macos/widgets/gui_widget_slider.png) | [![Slider (GTK4)](../../docs/screenshots/linux/widgets/gui_widget_slider.png)](../../docs/screenshots/linux/widgets/gui_widget_slider.png) |
| `SpinBox` | [![SpinBox (Win32)](../../docs/screenshots/windows/widgets/gui_widget_spin_box.png)](../../docs/screenshots/windows/widgets/gui_widget_spin_box.png) | [![SpinBox (Cocoa)](../../docs/screenshots/macos/widgets/gui_widget_spin_box.png)](../../docs/screenshots/macos/widgets/gui_widget_spin_box.png) | [![SpinBox (GTK4)](../../docs/screenshots/linux/widgets/gui_widget_spin_box.png)](../../docs/screenshots/linux/widgets/gui_widget_spin_box.png) |
| `DatePicker` | [![DatePicker (Win32)](../../docs/screenshots/windows/widgets/gui_widget_date_picker.png)](../../docs/screenshots/windows/widgets/gui_widget_date_picker.png) | [![DatePicker (Cocoa)](../../docs/screenshots/macos/widgets/gui_widget_date_picker.png)](../../docs/screenshots/macos/widgets/gui_widget_date_picker.png) | [![DatePicker (GTK4)](../../docs/screenshots/linux/widgets/gui_widget_date_picker.png)](../../docs/screenshots/linux/widgets/gui_widget_date_picker.png) |
| `Calendar` | [![Calendar (Win32)](../../docs/screenshots/windows/widgets/gui_widget_calendar.png)](../../docs/screenshots/windows/widgets/gui_widget_calendar.png) | [![Calendar (Cocoa)](../../docs/screenshots/macos/widgets/gui_widget_calendar.png)](../../docs/screenshots/macos/widgets/gui_widget_calendar.png) | [![Calendar (GTK4)](../../docs/screenshots/linux/widgets/gui_widget_calendar.png)](../../docs/screenshots/linux/widgets/gui_widget_calendar.png) |
| `ComboBox` | [![ComboBox (Win32)](../../docs/screenshots/windows/widgets/gui_widget_combo_box.png)](../../docs/screenshots/windows/widgets/gui_widget_combo_box.png) | [![ComboBox (Cocoa)](../../docs/screenshots/macos/widgets/gui_widget_combo_box.png)](../../docs/screenshots/macos/widgets/gui_widget_combo_box.png) | [![ComboBox (GTK4)](../../docs/screenshots/linux/widgets/gui_widget_combo_box.png)](../../docs/screenshots/linux/widgets/gui_widget_combo_box.png) |

### Data

| Kind | Windows (Win32) | macOS (Cocoa) | Linux (GTK4) |
|---|---|---|---|
| `DataList` | [![DataList (Win32)](../../docs/screenshots/windows/widgets/gui_widget_data_list.png)](../../docs/screenshots/windows/widgets/gui_widget_data_list.png) | [![DataList (Cocoa)](../../docs/screenshots/macos/widgets/gui_widget_data_list.png)](../../docs/screenshots/macos/widgets/gui_widget_data_list.png) | [![DataList (GTK4)](../../docs/screenshots/linux/widgets/gui_widget_data_list.png)](../../docs/screenshots/linux/widgets/gui_widget_data_list.png) |
| `ListView` | [![ListView (Win32)](../../docs/screenshots/windows/widgets/gui_widget_list_view.png)](../../docs/screenshots/windows/widgets/gui_widget_list_view.png) | [![ListView (Cocoa)](../../docs/screenshots/macos/widgets/gui_widget_list_view.png)](../../docs/screenshots/macos/widgets/gui_widget_list_view.png) | [![ListView (GTK4)](../../docs/screenshots/linux/widgets/gui_widget_list_view.png)](../../docs/screenshots/linux/widgets/gui_widget_list_view.png) |
| `TreeView` | [![TreeView (Win32)](../../docs/screenshots/windows/widgets/gui_widget_tree_view.png)](../../docs/screenshots/windows/widgets/gui_widget_tree_view.png) | [![TreeView (Cocoa)](../../docs/screenshots/macos/widgets/gui_widget_tree_view.png)](../../docs/screenshots/macos/widgets/gui_widget_tree_view.png) | [![TreeView (GTK4)](../../docs/screenshots/linux/widgets/gui_widget_tree_view.png)](../../docs/screenshots/linux/widgets/gui_widget_tree_view.png) |
| `DataGrid` | [![DataGrid (Win32)](../../docs/screenshots/windows/widgets/gui_widget_data_grid.png)](../../docs/screenshots/windows/widgets/gui_widget_data_grid.png) | [![DataGrid (Cocoa)](../../docs/screenshots/macos/widgets/gui_widget_data_grid.png)](../../docs/screenshots/macos/widgets/gui_widget_data_grid.png) | [![DataGrid (GTK4)](../../docs/screenshots/linux/widgets/gui_widget_data_grid.png)](../../docs/screenshots/linux/widgets/gui_widget_data_grid.png) |

### Feedback and dialogs

| Kind | Windows (Win32) | macOS (Cocoa) | Linux (GTK4) |
|---|---|---|---|
| `ProgressBar` | [![ProgressBar (Win32)](../../docs/screenshots/windows/widgets/gui_widget_progress_bar.png)](../../docs/screenshots/windows/widgets/gui_widget_progress_bar.png) | [![ProgressBar (Cocoa)](../../docs/screenshots/macos/widgets/gui_widget_progress_bar.png)](../../docs/screenshots/macos/widgets/gui_widget_progress_bar.png) | [![ProgressBar (GTK4)](../../docs/screenshots/linux/widgets/gui_widget_progress_bar.png)](../../docs/screenshots/linux/widgets/gui_widget_progress_bar.png) |
| `AlertDialog` | [![AlertDialog (Win32)](../../docs/screenshots/windows/widgets/gui_widget_alert_dialog.png)](../../docs/screenshots/windows/widgets/gui_widget_alert_dialog.png) | [![AlertDialog (Cocoa)](../../docs/screenshots/macos/widgets/gui_widget_alert_dialog.png)](../../docs/screenshots/macos/widgets/gui_widget_alert_dialog.png) | [![AlertDialog (GTK4)](../../docs/screenshots/linux/widgets/gui_widget_alert_dialog.png)](../../docs/screenshots/linux/widgets/gui_widget_alert_dialog.png) |
| `FileChooserDialog` | [![FileChooserDialog (Win32)](../../docs/screenshots/windows/widgets/gui_widget_file_chooser_dialog.png)](../../docs/screenshots/windows/widgets/gui_widget_file_chooser_dialog.png) | [![FileChooserDialog (Cocoa)](../../docs/screenshots/macos/widgets/gui_widget_file_chooser_dialog.png)](../../docs/screenshots/macos/widgets/gui_widget_file_chooser_dialog.png) | [![FileChooserDialog (GTK4)](../../docs/screenshots/linux/widgets/gui_widget_file_chooser_dialog.png)](../../docs/screenshots/linux/widgets/gui_widget_file_chooser_dialog.png) |
| `ColorDialog` | [![ColorDialog (Win32)](../../docs/screenshots/windows/widgets/gui_widget_color_dialog.png)](../../docs/screenshots/windows/widgets/gui_widget_color_dialog.png) | [![ColorDialog (Cocoa)](../../docs/screenshots/macos/widgets/gui_widget_color_dialog.png)](../../docs/screenshots/macos/widgets/gui_widget_color_dialog.png) | *Native since B-1450; capture not refreshed yet* |
| `FontDialog` | [![FontDialog (Win32)](../../docs/screenshots/windows/widgets/gui_widget_font_dialog.png)](../../docs/screenshots/windows/widgets/gui_widget_font_dialog.png) | [![FontDialog (Cocoa)](../../docs/screenshots/macos/widgets/gui_widget_font_dialog.png)](../../docs/screenshots/macos/widgets/gui_widget_font_dialog.png) | *Native since B-1450; capture not refreshed yet* |

### Drawing

| Kind | Windows (Win32) | macOS (Cocoa) | Linux (GTK4) |
|---|---|---|---|
| `Canvas` | [![Canvas inside drawing board](../../docs/screenshots/windows/apps/gui_drawing_board.png)](../../docs/screenshots/windows/apps/gui_drawing_board.png) | [![Canvas inside drawing board](../../docs/screenshots/macos/apps/gui_drawing_board.png)](../../docs/screenshots/macos/apps/gui_drawing_board.png) | [![Canvas inside drawing board](../../docs/screenshots/linux/apps/gui_drawing_board.png)](../../docs/screenshots/linux/apps/gui_drawing_board.png) |
| `Image` | [![Image (Win32)](../../docs/screenshots/windows/widgets/gui_widget_image.png)](../../docs/screenshots/windows/widgets/gui_widget_image.png) | [![Image (Cocoa)](../../docs/screenshots/macos/widgets/gui_widget_image.png)](../../docs/screenshots/macos/widgets/gui_widget_image.png) | [![Image (GTK4)](../../docs/screenshots/linux/widgets/gui_widget_image.png)](../../docs/screenshots/linux/widgets/gui_widget_image.png) |
| `VulkanCanvas` | [![VulkanCanvas (Win32)](../../docs/screenshots/windows/widgets/gui_widget_vulkan_canvas.png)](../../docs/screenshots/windows/widgets/gui_widget_vulkan_canvas.png) | *Unsupported (Vulkan; see MetalCanvas)* | [![VulkanCanvas (GTK4)](../../docs/screenshots/linux/widgets/gui_widget_vulkan_canvas.png)](../../docs/screenshots/linux/widgets/gui_widget_vulkan_canvas.png) |
| `MetalCanvas` | *Unavailable (Metal; see VulkanCanvas)* | [![MetalCanvas (Cocoa)](../../docs/screenshots/macos/widgets/gui_widget_metal_canvas.png)](../../docs/screenshots/macos/widgets/gui_widget_metal_canvas.png) | *Unavailable (Metal; see VulkanCanvas)* |

`Canvas` has no dedicated widget capture yet: the row links the paint case study
(Chapter 30), where the retained scene plus raster surface drives the editor — the
same native control the `gui_widget_*` pairs would show.

**Related shared APIs** (not widgets): menus (`create_menu`, `add_submenu`,
`add_menu_item`, `add_menu_item_with_shortcut`, `attach_menu_to_window`,
`attach_context_menu`, `set_menu_item_enabled`), clipboard
(`copy_to_clipboard`/`paste_from_clipboard`), programmatic dialogs
(`show_confirm_dialog` → `DialogResponse`), layout (`set_layout_root`,
`compute_layout`), focus (`focus`, `focus_next`, `focus_previous`,
`set_focusable`, `focus_order`), theming (`set_theme`, `set_theme_mode`,
`set_theme_override`), accessibility (`set_accessible_name`,
`set_accessible_description`), art (`stock_icon`, `native_stock_icon`),
lifecycle (`show`, `hide`, `remove`, `set_enabled`, `activate`, `reparent`).

**Canary contract:** `crates/native-gui/tests/functional_flow.rs` enumerates every kind above; adding
a variant without updating it fails the suite (Chapter 23).

*Sources:* `crates/native-gui-core/src/widgets.rs`, `crates/native-gui-core/src/ui.rs`, `docs/reference/widget-reference.md`,
`docs/decisions/cap-026-gpu-surface-contract.md`,
`.github/skills/add-widget/SKILL.md`.

**See also:** Chapter 5 (the widget model), Chapter 17 (the contract), Chapter 23
(porting a widget end to end).
