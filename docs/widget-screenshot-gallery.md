# Widget Screenshot Gallery

> **Visual Gallery Hub**:
> - [Example Application Gallery](example-gallery.md) — runnable application and widget walkthroughs with code links
> - [Cross-Platform Screenshot Matrix Gallery](screenshot-matrix-gallery.md) — 5-platform visual comparison matrix
> - [Widget Screenshot Gallery](widget-screenshot-gallery.md) — compact visual index of all primitive widgets
> - [Testing Matrix](testing-matrix.md) — canonical test status & capture evidence

This gallery provides a compact visual index of all primitive `gui_widget_*` controls. For a full 5-platform comparison matrix showing Windows, macOS, Linux, Android, and iOS side-by-side, see the **[Cross-Platform Screenshot Matrix Gallery](screenshot-matrix-gallery.md)**.

Images are generated and updated by:

```bash
# Capture Linux/GTK screenshots:
./scripts/capture_gui_widget_screenshots.sh

# Capture Windows screenshots:
powershell -ExecutionPolicy Bypass -File .\scripts\capture_windows_screenshots.ps1

# Regenerate galleries and manifests:
python3 scripts/update_screenshot_gallery.py
```

## Gallery

| Widget | Preview |
|---|---|
| [Window](widget-reference.md#window) | ![Window](screenshots/widgets/gui_widget_window.png) |
| [Container](widget-reference.md#container) | ![Container](screenshots/widgets/gui_widget_container.png) |
| [Label](widget-reference.md#label) | ![Label](screenshots/widgets/gui_widget_label.png) |
| [Button](widget-reference.md#button) | ![Button](screenshots/widgets/gui_widget_button.png) |
| [RadioButton](widget-reference.md#radiobutton) | ![RadioButton](screenshots/widgets/gui_widget_radio_button.png) |
| [Slider](widget-reference.md#slider) | ![Slider](screenshots/widgets/gui_widget_slider.png) |
| [SpinBox](widget-reference.md#spinbox) | ![SpinBox](screenshots/widgets/gui_widget_spin_box.png) |
| [Separator](widget-reference.md#separator) | ![Separator](screenshots/widgets/gui_widget_separator.png) |
| [GroupBox](widget-reference.md#groupbox) | ![GroupBox](screenshots/widgets/gui_widget_group_box.png) |
| [Tabs](widget-reference.md#tabs) | ![Tabs](screenshots/widgets/gui_widget_tabs.png) |
| [Image](widget-reference.md#image) | ![Image](screenshots/widgets/gui_widget_image.png) |
| [DatePicker](widget-reference.md#datepicker) | ![DatePicker](screenshots/widgets/gui_widget_date_picker.png) |
| [LinkLabel](widget-reference.md#linklabel) | ![LinkLabel](screenshots/widgets/gui_widget_link_label.png) |
| [ListView](widget-reference.md#listview) | Pending native capture |
| [TreeView](widget-reference.md#treeview) | ![TreeView](screenshots/widgets/gui_widget_tree_view.png) |
| [SplitPane](widget-reference.md#splitpane) | ![SplitPane](screenshots/widgets/gui_widget_split_pane.png) |
| [FileChooserDialog](widget-reference.md#filechooserdialog) | ![FileChooserDialog](screenshots/widgets/gui_widget_file_chooser_dialog.png) |
| [AlertDialog](widget-reference.md#alertdialog) | Pending native capture |
| [TextInput](widget-reference.md#textinput) | ![TextInput](screenshots/widgets/gui_widget_text_input.png) |
| [TextArea](widget-reference.md#textarea) | ![TextArea](screenshots/widgets/gui_widget_text_area.png) |
| [VulkanCanvas](widget-reference.md#vulkancanvas) | Pending native capture |
| [Checkbox](widget-reference.md#checkbox) | ![Checkbox](screenshots/widgets/gui_widget_checkbox.png) |
| [ComboBox](widget-reference.md#combobox) | ![ComboBox](screenshots/widgets/gui_widget_combo_box.png) |
| [ProgressBar](widget-reference.md#progressbar) | ![ProgressBar](screenshots/widgets/gui_widget_progress_bar.png) |
| [DataList](widget-reference.md#datalist) | ![DataList](screenshots/widgets/gui_widget_data_list.png) |
| [DataGrid](widget-reference.md#datagrid) | ![DataGrid](screenshots/widgets/gui_widget_data_grid.png) |

## Notes

- This page references expected screenshot output paths under `docs/screenshots/widgets`.
- If an image is missing, rerun the capture script and commit the generated `.png` assets.
