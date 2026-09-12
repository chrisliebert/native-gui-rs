# Example Application Gallery

The examples are executable reference applications for the shared `Ui` and
`UiEvent` APIs. Native examples use GTK4 on Linux or Win32 on Windows; Mock
twins exercise the same application flows without opening a window. Cocoa is
in development, while Android and iOS are future v2+ hosts with a separate
host-driven lifecycle contract.

For side-by-side platform comparisons, see the **[Cross-Platform Screenshot Matrix Gallery](screenshot-matrix-gallery.md)**.

## App-style applications

These examples show complete desktop workflows rather than one isolated
widget. Each has a headless Mock walkthrough where the application logic is
important enough to test independently of a display server.

| Application | Description | Native | Headless | Windows Preview | Linux Preview |
|---|---|---|---|---|---|
| TODO board | A kanban board with To Do, In Progress, and Done columns. It demonstrates shared app state, task movement, persistence, menus, selection, progress tracking, and a responsive layout root. | `gui_todo_board` | `mock_todo_board` | [![TODO Board Windows](screenshots/windows/apps/gui_todo_board.png)](screenshots/windows/apps/gui_todo_board.png) | Pending GTK capture |
| File manager | A cross-platform file browser with places, folder tree, tabs, breadcrumbs, filtering, bookmarks, dual-pane browsing, context menus, drag-and-drop, copy/move, trash, and properties. | `gui_file_manager` | `mock_file_manager` | [![File Manager Windows](screenshots/windows/apps/gui_file_manager.png)](screenshots/windows/apps/gui_file_manager.png) | Pending GTK capture |
| Notepad | A minimal native text editor with New, Open, Save, Save As, dirty-document state, text clipboard operations, file chooser flow, menus, and status feedback. | `gui_notepad` | `mock_notepad` | [![Notepad Windows](screenshots/windows/apps/gui_notepad.png)](screenshots/windows/apps/gui_notepad.png) | Pending GTK capture |
| Calculator | A native calculator with expression evaluation, scientific controls, undo, clipboard integration, error handling, and a status line for transient feedback. | `gui_calculator` | `mock_calculator` | [![Calculator Windows](screenshots/windows/apps/gui_calculator.png)](screenshots/windows/apps/gui_calculator.png) | Pending GTK capture |
| WYSIWYG designer | A visual UI designer built on native-gui-rs itself. It includes a grouped palette, retained Canvas, click-to-place and hit-test selection, inspector, widget tree, preview, undo/redo, and versioned JSON documents. | `gui_wysiwyg_editor` | `mock_wysiwyg_editor` | [![WYSIWYG Designer Windows](screenshots/windows/apps/gui_wysiwyg_editor.png)](screenshots/windows/apps/gui_wysiwyg_editor.png) | Pending GTK capture |

## Application and API demonstrations

| Example | Description | Screenshot |
|---|---|---|
| `gui_multi_widget` | Compact baseline showing several controls attached to one native window. | Pending capture |
| `gui_spin_control` | Composite speed-control pattern built from a checkbox and selector controls. | Pending capture |
| `gui_declarative_demo` | Declarative widget-tree construction and state binding demonstration. | Pending capture |
| `gui_event_dispatch` | Event polling, dispatch, callbacks, and resize-aware layout in one small application. | Pending capture |
| `gui_menu_example` | Native menu bars, menu items, shortcuts, and selection events. | Pending capture |
| `gui_vulkan_paint` | Native window integration for an animated Vulkan drawing surface. Enable `vulkan-demo` for the renderer. | Pending capture |

## Widget examples

Each widget example is intentionally small and focused. The screenshots below
are GTK reference captures from `docs/screenshots/widgets`; they show the
native surface exercised by the corresponding example.

| Example | Description | Screenshot |
|---|---|---|
| `gui_widget_window` | Creates and shows a native window. | ![Window example](screenshots/widgets/gui_widget_window.png) |
| `gui_widget_container` | Attaches child widgets in a container. | ![Container example](screenshots/widgets/gui_widget_container.png) |
| `gui_widget_container_scroll` | Scrollable container content and viewport behavior. | ![Scrollable container example](screenshots/widgets/gui_widget_container_scroll.png) |
| `gui_widget_container_directions` | Vertical and horizontal container directions. | ![Container directions example](screenshots/widgets/gui_widget_container_directions.png) |
| `gui_widget_label` | Static text display. | ![Label example](screenshots/widgets/gui_widget_label.png) |
| `gui_widget_button` | Clickable button and click event flow. | ![Button example](screenshots/widgets/gui_widget_button.png) |
| `gui_widget_radio_button` | Mutually exclusive option selection. | ![Radio button example](screenshots/widgets/gui_widget_radio_button.png) |
| `gui_widget_checkbox` | Boolean state and checked-change events. | ![Checkbox example](screenshots/widgets/gui_widget_checkbox.png) |
| `gui_widget_slider` | Numeric range selection with a slider. | ![Slider example](screenshots/widgets/gui_widget_slider.png) |
| `gui_widget_spin_box` | Numeric entry with bounded stepping. | ![Spin box example](screenshots/widgets/gui_widget_spin_box.png) |
| `gui_widget_separator` | Native visual separation between groups of controls. | ![Separator example](screenshots/widgets/gui_widget_separator.png) |
| `gui_widget_group_box` | Labeled grouping of related controls. | ![Group box example](screenshots/widgets/gui_widget_group_box.png) |
| `gui_widget_tabs` | Multiple views in a tabbed native surface. | ![Tabs example](screenshots/widgets/gui_widget_tabs.png) |
| `gui_widget_image` | Loads and displays a checked-in raster image asset. | ![Image example](screenshots/widgets/gui_widget_image.png) |
| `gui_widget_date_picker` | Native date selection control. | ![Date picker example](screenshots/widgets/gui_widget_date_picker.png) |
| `gui_widget_link_label` | Link-styled label and activation behavior. | ![Link label example](screenshots/widgets/gui_widget_link_label.png) |
| `gui_widget_list_view` | Selectable list rows and indexed selection events. | Pending capture |
| `gui_widget_tree_view` | Hierarchical tree data with selection and expansion. | ![Tree view example](screenshots/widgets/gui_widget_tree_view.png) |
| `gui_widget_split_pane` | Resizable panes for related content. | ![Split pane example](screenshots/widgets/gui_widget_split_pane.png) |
| `gui_widget_file_chooser_dialog` | Native file chooser and selection/cancel events. | ![File chooser example](screenshots/widgets/gui_widget_file_chooser_dialog.png) |
| `gui_widget_alert_dialog` | Native informational, warning, and error alerts. | ![Alert dialog example](screenshots/widgets/gui_widget_alert_dialog.png) |
| `gui_widget_text_input` | Single-line text entry and submission events. | ![Text input example](screenshots/widgets/gui_widget_text_input.png) |
| `gui_widget_text_area` | Multiline text editing with word wrapping. | ![Text area example](screenshots/widgets/gui_widget_text_area.png) |
| `gui_widget_data_list` | Structured list data with selection and clipboard support. | ![Data list example](screenshots/widgets/gui_widget_data_list.png) |
| `gui_widget_data_grid` | Sortable and filterable task table with selection and activation. | ![Data grid example](screenshots/widgets/gui_widget_data_grid.png) |
| `gui_widget_combo_box` | Compact option selection from a drop-down. | ![Combo box example](screenshots/widgets/gui_widget_combo_box.png) |
| `gui_widget_progress_bar` | Progress reporting for bounded work. | ![Progress bar example](screenshots/widgets/gui_widget_progress_bar.png) |
| `gui_widget_background_colors` | Per-widget background styling through the shared API. | ![Background colors example](screenshots/widgets/gui_widget_background_colors.png) |
| `gui_widget_vulkan_canvas` | Embeds a native host surface for Vulkan rendering. | Pending capture |

## Running the examples

Run a headless application walkthrough with:

```bash
cargo run --example mock_file_manager
cargo run --example mock_wysiwyg_editor
```

Run a native GTK example on Linux with:

```bash
cargo run --features gtk-backend --example gui_todo_board
```

To capture the pending native screenshots, install GTK4, `xvfb`, and one of
ImageMagick, `scrot`, or `gnome-screenshot`, then run the widget capture
script. The current capture script intentionally targets `gui_widget_*`
examples; app-style captures should be added under
`docs/screenshots/apps/` once they can be captured on a native-capable host.
