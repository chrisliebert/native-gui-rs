# Appendix A — Widget Quick Reference

One table for the whole vocabulary at the tracked version (`native-gui-rs 0.1.1`).
For full per-widget detail see `docs/widget-reference.md` in the repository (the
canonical reference); for design intent see `docs/widget-expansion-roadmap.md`.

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
| `Button` | Push button | `set_text`, `set_enabled` | `Clicked` (also via `activate`) | `BUTTON` / `Button` / `NSButton` |
| `Checkbox` | Boolean toggle | `set_checked`, `set_text` | `Toggled` | `BUTTON (BS_AUTOCHECKBOX)` / `CheckButton` / `NSButton` |
| `RadioButton` | Grouped exclusive choice | `set_checked`, `set_group_name` | `Toggled` | `BUTTON (BS_AUTORADIOBUTTON)` / `CheckButton` (radio) / `NSButton` (radio) |
| `Slider` | Continuous value | `set_range`, `set_step`, `set_value` | `ValueChanged` | `msctls_trackbar32` / `Scale` / `NSSlider` |
| `SpinBox` | Numeric stepper | `set_range`, `set_step`, `set_value` | `ValueChanged` | `msctls_updown32`+`EDIT` / `SpinButton` / `NSStepper`+field |
| `ProgressBar` | Task progress | `set_range`, `set_value` | `ProgressChanged` (app-driven) | `msctls_progress32` / `ProgressBar` / `NSProgressIndicator` |
| `Separator` | Visual divider | (size via `set_size`) | — | `STATIC (SS_ETCHED*)` / `Separator` / `NSBox` |
| `GroupBox` | Labeled frame | `set_text` | — | `BUTTON (BS_GROUPBOX)` / `Frame` / `NSBox` |
| `Tabs` | Page switcher | `set_tab_items`, `set_selected_index` | `SelectionChanged` | `SysTabControl32` / `Notebook` / `NSTabView` |
| `Image` | Bitmap display | `set_image_source`, `set_image_fit`† | — | `STATIC (SS_BITMAP)` / `Picture` / `NSImageView` |
| `DatePicker` | Date entry | `set_date_value` | `DateChanged` | `DATETIMEPICK_CLASS` / `Entry` + calendar popover / `NSDatePicker` |
| `LinkLabel` | Hyperlink text | `set_text`, `set_link_url` | `LinkActivated` | `SysLink`-class / `LinkButton` / `NSButton` (link style) |
| `TextInput` | Single-line text | `set_text`, clipboard APIs | `TextChanged`, `TextSubmitted` | `EDIT` (subclassed for Enter) / `Entry` / `NSTextField` |
| `TextArea` | Multi-line text | `set_text`, clipboard APIs | `TextChanged` | `EDIT (ES_MULTILINE)` / `TextView`+`ScrolledWindow` / `NSTextView` |
| `ComboBox` | Choice from list | `set_data_list_items`, `set_selected_index` | `SelectionChanged` | `COMBOBOX` / `DropDown` / `NSPopUpButton` |
| `DataList` | Simple list | `set_data_list_items`, `set_selected_index`, `set_selected_indices`, `set_row_drag` | `SelectionChanged`, `MultiSelectionChanged`, `Activated`, `DragStarted`/`Dropped` | `LISTBOX` / `ListBox` / `NSTableView`-class |
| `ListView` | Multi-column list | as `DataList` | as `DataList` | `LISTBOX`/list-view variants / `ListBox` / `NSTableView` |
| `TreeView` | Hierarchy (first cut: indented rows) | `set_tree_items`, `set_selected_index`, drag setters | `SelectionChanged`, `Activated`, drag pair | `LISTBOX` / `ListBox` (indented) / outline-view class |
| `DataGrid` | Table with cell features | `set_data_grid_rows`, `set_data_grid_model`, row height/col width, frozen panes, selection | `GridCellClicked`, `GridSelectionChanged`, `GridCellEditingStarted/Finished`, `Activated` | dedicated grid class / `TextView`-grid / `NSTableView` |
| `Canvas` | Retained scene + raster surface | `set_canvas_scene`, `set_canvas_surface`† | `PointerDown/Move/Up`, `KeyDown/KeyUp` | custom class (GDI) / `DrawingArea` / `NSView` |
| `VulkanCanvas` | GPU host surface | `set_size`, `draw_demo_cube`, `vulkan_canvas_handle` | pointer/key where supported | custom class / `DrawingArea`+native window / `NSView`+layer |
| `FileChooserDialog` | Native file/folder picker | `set_text` (label), `set_file_chooser_mode`† | `SelectionChanged` (path or cancel) | `GetOpenFileName`-family / `FileChooserDialog` / `NSOpenPanel` |
| `AlertDialog` | Native alert with severity | `set_text`, `set_alert_level` | (none — fire and forget) | `MessageBoxW` / `MessageDialog` / `NSAlert` |
| `ColorDialog` | Portable colour picker (RGBA) | `set_color_dialog_data` (initial colour, custom palette, flags) | `ColorChanged` (live, capability-gated), `ColorSelected` (accept/cancel) | native mappings tracked as B-095; Mock reference today |
| `FontDialog` | Portable font picker | `set_font_dialog_data` (descriptor, effects, size range) | `FontChanged` (live, clamped), `FontSelected` (accept/cancel), `HelpRequested` where supported | native mappings tracked as B-097; Mock reference today |
| `Toolbar` | Tool strip with stable tool ids | `set_toolbar_items`, `set_toolbar_orientation`, `update_tool`, `set_tool_state` (silent, radio-exclusive) | `ToolActivated`, `ToolToggled`, `ToolDropdown`, `ToolHovered`, `ToolContext` | `TOOLBARCLASSNAME` (B-390) / `Box` composition pending (B-391) / `NSToolbar` pending (B-392) |

† Capability-guarded setter: lanes without support return
`UnsupportedCapability` (Chapters 17, 22).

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

**Canary contract:** `tests/functional_flow.rs` enumerates every kind above; adding
a variant without updating it fails the suite (Chapter 23).

## Visual atlas

One committed capture per kind, from the `gui_widget_*` example named in the middle
column (the Windows Win32 lane the generated `docs/screenshot-gallery.md`
publishes; the `Toolbar` row shows its current Linux GTK4 (XFCE4) cell because
the Windows cell predates the creation-time migration, tracked as `B-517`).
Three kinds have no per-kind capture yet and say so, with their status — the atlas
never substitutes a mockup (Chapter 25).

| Kind | Example binary | Rendered control (capture lane) |
|---|---|---|
| `Window` | `gui_widget_window` | ![Window rendered on Windows Win32](../../docs/screenshots/windows/widgets/gui_widget_window.png) |
| `Container` | `gui_widget_container` | ![Container rendered on Windows Win32](../../docs/screenshots/windows/widgets/gui_widget_container.png) |
| `SplitPane` | `gui_widget_split_pane` | ![SplitPane rendered on Windows Win32](../../docs/screenshots/windows/widgets/gui_widget_split_pane.png) |
| `Label` | `gui_widget_label` | ![Label rendered on Windows Win32](../../docs/screenshots/windows/widgets/gui_widget_label.png) |
| `Button` | `gui_widget_button` | ![Button rendered on Windows Win32](../../docs/screenshots/windows/widgets/gui_widget_button.png) |
| `Checkbox` | `gui_widget_checkbox` | ![Checkbox rendered on Windows Win32](../../docs/screenshots/windows/widgets/gui_widget_checkbox.png) |
| `RadioButton` | `gui_widget_radio_button` | ![RadioButton rendered on Windows Win32](../../docs/screenshots/windows/widgets/gui_widget_radio_button.png) |
| `Slider` | `gui_widget_slider` | ![Slider rendered on Windows Win32](../../docs/screenshots/windows/widgets/gui_widget_slider.png) |
| `SpinBox` | `gui_widget_spin_box` | ![SpinBox rendered on Windows Win32](../../docs/screenshots/windows/widgets/gui_widget_spin_box.png) |
| `ProgressBar` | `gui_widget_progress_bar` | ![ProgressBar rendered on Windows Win32](../../docs/screenshots/windows/widgets/gui_widget_progress_bar.png) |
| `Separator` | `gui_widget_separator` | ![Separator rendered on Windows Win32](../../docs/screenshots/windows/widgets/gui_widget_separator.png) |
| `GroupBox` | `gui_widget_group_box` | ![GroupBox rendered on Windows Win32](../../docs/screenshots/windows/widgets/gui_widget_group_box.png) |
| `Tabs` | `gui_widget_tabs` | ![Tabs rendered on Windows Win32](../../docs/screenshots/windows/widgets/gui_widget_tabs.png) |
| `Image` | `gui_widget_image` | ![Image rendered on Windows Win32](../../docs/screenshots/windows/widgets/gui_widget_image.png) |
| `DatePicker` | `gui_widget_date_picker` | ![DatePicker rendered on Windows Win32](../../docs/screenshots/windows/widgets/gui_widget_date_picker.png) |
| `LinkLabel` | `gui_widget_link_label` | ![LinkLabel rendered on Windows Win32](../../docs/screenshots/windows/widgets/gui_widget_link_label.png) |
| `TextInput` | `gui_widget_text_input` | ![TextInput rendered on Windows Win32](../../docs/screenshots/windows/widgets/gui_widget_text_input.png) |
| `TextArea` | `gui_widget_text_area` | ![TextArea rendered on Windows Win32](../../docs/screenshots/windows/widgets/gui_widget_text_area.png) |
| `ComboBox` | `gui_widget_combo_box` | ![ComboBox rendered on Windows Win32](../../docs/screenshots/windows/widgets/gui_widget_combo_box.png) |
| `DataList` | `gui_widget_data_list` | ![DataList rendered on Windows Win32](../../docs/screenshots/windows/widgets/gui_widget_data_list.png) |
| `ListView` | `gui_widget_list_view` | ![ListView rendered on Windows Win32](../../docs/screenshots/windows/widgets/gui_widget_list_view.png) |
| `TreeView` | `gui_widget_tree_view` | ![TreeView rendered on Windows Win32](../../docs/screenshots/windows/widgets/gui_widget_tree_view.png) |
| `DataGrid` | `gui_widget_data_grid` | ![DataGrid rendered on Windows Win32](../../docs/screenshots/windows/widgets/gui_widget_data_grid.png) |
| `Canvas` | ``gui_paint`, `gui_wysiwyg_editor`` | *No per-kind capture yet — Canvas renders inside the application case studies (Chapters 30 and 32)* |
| `VulkanCanvas` | `gui_widget_vulkan_canvas` | ![VulkanCanvas rendered on Windows Win32](../../docs/screenshots/windows/widgets/gui_widget_vulkan_canvas.png) |
| `FileChooserDialog` | `gui_widget_file_chooser_dialog` | ![FileChooserDialog rendered on Windows Win32](../../docs/screenshots/windows/widgets/gui_widget_file_chooser_dialog.png) |
| `AlertDialog` | `gui_widget_alert_dialog` | ![AlertDialog rendered on Windows Win32](../../docs/screenshots/windows/widgets/gui_widget_alert_dialog.png) |
| `ColorDialog` | `— (Mock reference)` | *No native capture yet — the GTK4/Win32/Cocoa mappings are tracked as B-095* |
| `FontDialog` | `— (Mock reference)` | *No native capture yet — the GTK4/Win32/Cocoa mappings are tracked as B-097* |
| `Toolbar` | `gui_widget_toolbar` | ![Toolbar rendered on Linux GTK4 (XFCE4)](../../docs/screenshots/linux-xfce4/widgets/gui_widget_toolbar.png) |

*Figure A.1: The widget vocabulary, rendered — one committed capture per `WidgetKind`, named by its `gui_widget_*` example (Windows Win32 lane unless the caption says otherwise); the three kinds without a per-kind capture carry their status instead of a stand-in, and every cell re-captures through the pipeline of Chapter 25 when its lane is re-baselined.*

*Sources:* `src/widgets.rs`, `src/ui.rs`, `docs/widget-reference.md`,
`.github/skills/add-widget/SKILL.md`.

**See also:** Chapter 5 (the widget model), Chapter 17 (the contract), Chapter 23
(porting a widget end to end).
