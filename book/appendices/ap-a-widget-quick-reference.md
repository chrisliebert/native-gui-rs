# Appendix A — Widget Quick Reference

One table for the whole vocabulary at the tracked version (`Native GUI 0.1.1`).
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
| `RadioButton` | Grouped exclusive choice | `set_checked`, `set_group_name` | `Toggled` | `BUTTON (BS_AUTORADIOBUTTON)` / `CheckButton` (radio) / `NSButton` (radio) |
| `Slider` | Continuous value | `set_range`, `set_step`, `set_value` | `ValueChanged` | `msctls_trackbar32` / `Scale` / `NSSlider` |
| `SpinBox` | Numeric stepper | `set_range`, `set_step`, `set_value` | `ValueChanged` | `msctls_updown32`+`EDIT` / `SpinButton` / `NSStepper`+field |
| `ProgressBar` | Task progress | `set_range`, `set_value` | `ProgressChanged` (app-driven) | `msctls_progress32` / `ProgressBar` / `NSProgressIndicator` |
| `Separator` | Visual divider | (size via `set_size`) | — | `STATIC (SS_ETCHED*)` / `Separator` / `NSBox` |
| `GroupBox` | Labeled frame | `set_text` | — | `BUTTON (BS_GROUPBOX)` / `Frame` / `NSBox` |
| `Tabs` | Page switcher | `set_tab_items`, `set_selected_index` | `SelectionChanged` | `SysTabControl32` / `Notebook` / `NSTabView` |
| `Image` | Bitmap display | `set_image_source`, `set_image_fit`† | — | `STATIC (SS_BITMAP)` / `Picture` / `NSImageView` |
| `DatePicker` | Date entry | `set_date_value` | `DateChanged` | `DATETIMEPICK_CLASS` / `Entry` (formatted) / `NSDatePicker` |
| `Calendar` | Calendar-view date selection | `set_calendar_selected_dates`, `set_calendar_bounds`, `set_calendar_first_day_of_week`, `set_calendar_selection_mode` | `CalendarDateSelected`, `CalendarMonthChanged` (shared vocabulary; native wiring lane-dependent) | Mock complete; Cocoa `NSDatePicker` supports single-date selection, bounds, first weekday and both events (B-716); GTK verification (B-722) and Win32 mapping (B-723) pending |
| `LinkLabel` | Hyperlink text | `set_text`, `set_link_url` | `LinkActivated` | `SysLink`-class / `LinkButton` / `NSButton` (link style) |
| `TextInput` | Single-line text | `set_text`, `set_text_selection`, clipboard APIs | `TextChanged`, `TextSubmitted` | `EDIT` (subclassed for Enter) / `Entry` / `NSTextField` |
| `TextArea` | Multi-line text | `set_text`, `set_text_selection`, clipboard APIs | `TextChanged` | `EDIT (ES_MULTILINE)` / `TextView`+`ScrolledWindow` / `NSTextView` |
| `ComboBox` | Choice from list | `set_data_list_items`, `set_selected_index` | `SelectionChanged` | `COMBOBOX` / `DropDown` / `NSPopUpButton` |
| `DataList` | Simple list | `set_data_list_items`, `set_selected_index`, `set_selected_indices`, `set_row_drag` | `SelectionChanged`, `MultiSelectionChanged`, `Activated`, `DragStarted`/`Dropped` | `LISTBOX` / `ListBox` / `NSTableView`-class |
| `ListView` | Multi-column list | as `DataList` + `set_list_columns`/`set_list_rows` (column model; native mappings tracked as `B-562`–`B-564`) | as `DataList` | `LISTBOX`/list-view variants / `ListBox` / `NSTableView` |
| `TreeView` | Hierarchy (first cut: indented rows) | `set_tree_items`, `set_selected_index`, drag setters | `SelectionChanged`, `Activated`, drag pair | `LISTBOX` / `ListBox` (indented) / outline-view class |
| `DataGrid` | Table with cell features | `set_data_grid_rows`, `set_data_grid_model`, row height/col width, frozen panes, selection | `GridCellClicked`, `GridSelectionChanged`, `GridCellEditingStarted/Finished`, `Activated` | dedicated grid class / custom-painted `DrawingArea` grid / `NSTableView` |
| `Canvas` | Retained scene + raster surface | `set_canvas_scene`, `set_canvas_surface`† | `PointerDown/Move/Up`, `KeyDown/KeyUp` | custom class (GDI) / `DrawingArea` / `NSView` |
| `VulkanCanvas` | GPU host surface on Win32/GTK4; shared capability/degradation policy with Mock fallback simulation; Cocoa returns `UnsupportedCapability("vulkan_surface")` | `set_size`, `draw_demo_cube`, `vulkan_canvas_handle` | pointer/key where supported | custom class / `DrawingArea`+native window / typed `UnsupportedCapability("vulkan_surface")` refusal (CAP-026; [decision](../../docs/decisions/cap-026-gpu-surface-contract.md)) |
| `MetalCanvas` | Native Apple Silicon Metal surface (`CAMetalLayer`); Cocoa implements the `metal_surface` capability, Win32/GTK4 report it unavailable and refuse with `UnsupportedCapability("metal_surface")` | `set_size`, `draw_demo_cube`, `metal_canvas_handle` | pointer/key where supported | typed refusal / typed refusal / `NSView`+`CAMetalLayer`+`MTLDevice` (B-1155; [decision](../../docs/decisions/cap-026-gpu-surface-contract.md)) |
| `FileChooserDialog` | Native file/folder picker | `set_text` (label), `set_file_chooser_mode`†, `set_icon` | `SelectionChanged` (path or cancel) | `GetOpenFileName`-family / `FileDialog` / `NSOpenPanel` |
| `AlertDialog` | Native alert with severity | `set_text`, `set_alert_level` | (none — fire and forget) | `MessageBoxW` / `AlertDialog` / `NSAlert` |
| `ColorDialog` | Portable colour picker (RGBA) | `set_color_dialog_data` (initial colour, custom palette, flags) | `ColorChanged` (live, capability-gated), `ColorSelected` (accept/cancel) | Mock reference; Cocoa `NSColorPanel` (B-691); GTK/Win32 mappings tracked as B-095 |
| `FontDialog` | Portable font picker | `set_font_dialog_data` (descriptor, effects, size range) | `FontChanged` (live, clamped), `FontSelected` (accept/cancel), `HelpRequested` where supported | Mock reference; Cocoa `NSFontPanel` (B-691); GTK/Win32 mappings tracked as B-097 |
| `Toolbar` | Tool strip with stable tool ids, art-provider icons (`IconRole`), and per-tool accessible names (`ToolSpec::accessible_label` / `accessible_name()`) | `set_toolbar_items`, `set_toolbar_orientation`, `update_tool`, `set_tool_state` (silent, radio-exclusive) | `ToolActivated`, `ToolToggled`, `ToolDropdown`, `ToolHovered`, `ToolContext` | `TOOLBARCLASSNAME` + `ILC_COLOR32` icon image list (B-390/B-483) / `Box` composition with `gtk::Image` icons (B-435/B-483) / `NSToolbar` (horizontal only) |

† Capability-guarded setter: lanes without support return
`UnsupportedCapability` (Chapters 17, 22).

## Visual atlas

Captured kinds rendered as the native control the reference lane draws, grouped by the
same categories the Controls Lab catalog uses. The captures are the repository's
own Windows Win32 screenshots (the full per-lane set lives in
`docs/screenshot-gallery.md`); ColorDialog and FontDialog rows state the remaining
GTK/Win32 mappings instead of showing placeholders. Calendar has a dedicated `gui_widget_calendar` example (B-716); its
macOS capture lands with the next capture run, and it remains a partial native contract; see its
[reference entry](../../docs/reference/widget-reference.md#calendar).

### Layout

| Kind | Rendered control (Win32 reference lane) |
|---|---|
| `Window` | ![Window](../../docs/screenshots/windows/widgets/gui_widget_window.png) |
| `Container` | ![Container](../../docs/screenshots/windows/widgets/gui_widget_container.png) |
| `Separator` | ![Separator](../../docs/screenshots/windows/widgets/gui_widget_separator.png) |
| `GroupBox` | ![GroupBox](../../docs/screenshots/windows/widgets/gui_widget_group_box.png) |
| `SplitPane` | ![SplitPane](../../docs/screenshots/windows/widgets/gui_widget_split_pane.png) |
| `Tabs` | ![Tabs](../../docs/screenshots/windows/widgets/gui_widget_tabs.png) |
| `Toolbar` | ![Toolbar](../../docs/screenshots/windows/widgets/gui_widget_toolbar.png) |

### Text and choice

| Kind | Rendered control (Win32 reference lane) |
|---|---|
| `Label` | ![Label](../../docs/screenshots/windows/widgets/gui_widget_label.png) |
| `LinkLabel` | ![LinkLabel](../../docs/screenshots/windows/widgets/gui_widget_link_label.png) |
| `Button` | ![Button](../../docs/screenshots/windows/widgets/gui_widget_button.png) |
| `Checkbox` | ![Checkbox](../../docs/screenshots/windows/widgets/gui_widget_checkbox.png) |
| `RadioButton` | ![RadioButton](../../docs/screenshots/windows/widgets/gui_widget_radio_button.png) |

### Input

| Kind | Rendered control (Win32 reference lane) |
|---|---|
| `TextInput` | ![TextInput](../../docs/screenshots/windows/widgets/gui_widget_text_input.png) |
| `TextArea` | ![TextArea](../../docs/screenshots/windows/widgets/gui_widget_text_area.png) |
| `Slider` | ![Slider](../../docs/screenshots/windows/widgets/gui_widget_slider.png) |
| `SpinBox` | ![SpinBox](../../docs/screenshots/windows/widgets/gui_widget_spin_box.png) |
| `DatePicker` | ![DatePicker](../../docs/screenshots/windows/widgets/gui_widget_date_picker.png) |
| `ComboBox` | ![ComboBox](../../docs/screenshots/windows/widgets/gui_widget_combo_box.png) |

### Data

| Kind | Rendered control (Win32 reference lane) |
|---|---|
| `DataList` | ![DataList](../../docs/screenshots/windows/widgets/gui_widget_data_list.png) |
| `ListView` | ![ListView](../../docs/screenshots/windows/widgets/gui_widget_list_view.png) |
| `TreeView` | ![TreeView](../../docs/screenshots/windows/widgets/gui_widget_tree_view.png) |
| `DataGrid` | ![DataGrid](../../docs/screenshots/windows/widgets/gui_widget_data_grid.png) |

### Feedback and dialogs

| Kind | Rendered control (Win32 reference lane) |
|---|---|
| `ProgressBar` | ![ProgressBar](../../docs/screenshots/windows/widgets/gui_widget_progress_bar.png) |
| `AlertDialog` | ![AlertDialog](../../docs/screenshots/windows/widgets/gui_widget_alert_dialog.png) |
| `FileChooserDialog` | ![FileChooserDialog](../../docs/screenshots/windows/widgets/gui_widget_file_chooser_dialog.png) |
| `ColorDialog` | *Pending*: shared model + Mock reference only today; native mappings tracked as B-095 |
| `FontDialog` | *Pending*: shared model + Mock reference only today; native mappings tracked as B-097 |

### Drawing

| Kind | Rendered control (Win32 reference lane) |
|---|---|
| `Canvas` | ![Canvas inside the drawing board app](../../docs/screenshots/windows/apps/gui_drawing_board.png) |
| `Image` | ![Image](../../docs/screenshots/windows/widgets/gui_widget_image.png) |
| `VulkanCanvas` | ![VulkanCanvas](../../docs/screenshots/windows/widgets/gui_widget_vulkan_canvas.png) |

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
