# Widget Reference

This document is a detailed reference for every shared `WidgetKind` in `native-gui-rs`.

It covers:
- Purpose and common usage.
- Supported options (metadata and `Ui` setter APIs).
- Emitted events (`UiEvent`).
- Example source file.
- Screenshot image path produced by `scripts/capture_gui_widget_screenshots.sh`.

## Shared option model

Most widgets can use these shared APIs:
- `Ui::set_size(widget_id, width, height)`
- `Ui::set_position(widget_id, x, y)`
- `Ui::set_background_color(widget_id, Color::rgb(r, g, b))` — GTK paints via CSS, Win32 paints child controls via `WM_CTLCOLOR*` brush props (B-011)
- `Ui::set_text(widget_id, text)`

Widget lifecycle APIs (all widgets, all backends):
- `Ui::hide(widget_id)` — hides a widget without removing it (`Ui::show(...)` shows it again)
- `Ui::remove(widget_id)` — removes a widget and, recursively, its descendants
- `Ui::set_enabled(widget_id, enabled)` — enables/disables interaction (`WidgetSpec::enabled` records the state)
- `Ui::app_data_dir()` — platform app-data directory (XDG data home / `%APPDATA%` / temp dir on Mock) for persisting app state

Widget-family-specific APIs:
- Checkable: `Ui::set_checked(...)`
- Numeric/range: `Ui::set_value(...)`, `Ui::set_range(...)`, `Ui::set_step(...)`
- Selection: `Ui::set_selected_index(...)`
- Data views: `Ui::set_data_list_items(...)`, `Ui::set_data_grid_rows(...)`
- Clipboard: `Ui::copy_to_clipboard(...)`, `Ui::paste_from_clipboard(...)` — works on `DataList`/`ListView`/`DataGrid` and text widgets (`TextInput`/`TextArea`/`Label`); GTK and Win32 route through the OS clipboard (Win32 `CF_UNICODETEXT` via `OpenClipboard`/`GlobalAlloc`, B-053), with an in-memory `Ui` mirror fallback
- Containers/layout: `Ui::set_container_direction(...)`, `Ui::set_container_scroll(...)`
- Dialog/image/date/link: `Ui::set_alert_level(...)`, `Ui::set_image_source(...)`, `Ui::set_date_value(...)`, `Ui::set_link_url(...)`
- Tooltips: `Ui::set_tooltip(...)` (Mock/GTK/Win32 paint natively; Win32 uses per-widget `TOOLTIPS_CLASSW` controls, B-051 — compile-verified on Windows CI)
- Accessibility: `Ui::set_accessible_name(...)`, `Ui::set_accessible_description(...)`, `Ui::accessibility(...)` — see [Accessibility metadata](#accessibility-metadata) (CAP-001a)

Event surface (`UiEvent`) relevant to widgets:
- `Clicked`
- `Toggled`
- `TextChanged`
- `TextSubmitted` (TextInput, Enter pressed)
- `SelectionChanged` — carries `selected: Option<String>` plus `index: Option<usize>`; prefer `index` for row identity (titles are not unique)
- `Activated` — `{ widget_id, index }` row/line activation (double-click on `ListView`/`DataList`/`TreeView` rows and `DataGrid` lines)
- `ValueChanged`
- `DateChanged`
- `LinkActivated`
- `ProgressChanged`
- `PointerDown`, `PointerMove`, `PointerUp` — Canvas pointer input with local coordinates and button identity.
- `KeyDown`, `KeyUp` — Canvas keyboard input with key name and modifier state.

Blocking dispatch: `Ui::wait_event()` blocks inside the platform event system
(GTK main context / Win32 `GetMessageW`) until the next event, then returns it
after running the layout-root and callback hooks; `Ui::poll_event()` stays
non-blocking for legacy busy loops.

## Accessibility metadata

Every widget carries portable accessibility metadata (CAP-001):
- `WidgetSpec.accessibility: AccessibilitySpec { name, description, role }` — the role is derived from the widget kind at creation time (`AccessibleRole::for_kind`); `name`/`description` start empty and native mappings fall back to the control's visible text where the platform derives one.
- `Ui::set_accessible_name(widget_id, name)` / `Ui::set_accessible_description(widget_id, description)` — update the shared spec and forward to the backend.
- `Ui::accessibility(widget_id) -> Option<&AccessibilitySpec>` — read-only access to the metadata.
- `WidgetSpec::with_accessible_name(...)` / `with_accessible_description(...)` — builders for declarative specs.
- `AccessibilityState::of(&WidgetSpec)` derives `enabled`/`checked`/`selected` at announcement time; `AccessibleRole::default_actions()` reports the action vocabulary (`press`, `toggle`, `increment`, `decrement`, `expand`, `collapse`, `open`, `select`).

Backend contract: `Backend::set_accessible_name`/`set_accessible_description` default to a typed `GuiError::UnsupportedCapability` — a backend without a native accessibility bridge fails loudly instead of silently ignoring the request. Mock stores the metadata; Win32 serves it through `WM_GETOBJECT`/`IAccessible` for `Window`/`Container`/`SplitPane`/`Canvas`/`DataGrid` (B-206) and returns the typed error for standard controls until B-221 adds their accessible objects; GTK AT-SPI and Cocoa NSAccessibility application is tracked in B-205/B-207.

## Focus and tab order

Portable focus model (CAP-002):
- `Ui::set_focusable(widget_id, focusable)` — overrides the per-kind focusability default (`WidgetSpec.focusable`).
- `Ui::is_focusable(widget_id) -> Option<bool>` — resolved focusability (explicit override, else the per-kind default).
- `Ui::focus(widget_id)` / `Ui::focused() -> Option<WidgetId>` — programmatic focus and the current focus record.
- `Ui::focus_order() -> Vec<WidgetId>` — tab order: focusable widgets whose own and ancestors' `enabled` flags allow input, in creation order.
- `Ui::focus_next()` / `Ui::focus_previous()` — wrap-around traversal; returns the newly focused widget, or `None` when nothing is focusable.
- `UiEvent::FocusChanged { widget_id, focused }` — focus transitions (Mock emits on every programmatic focus step; native producers land in B-224).

Backend contract: `Backend::set_focus`/`set_focusable` default to a typed `GuiError::UnsupportedCapability`, so native backends fail loudly until their focus mapping lands (B-224). Removing the focused widget clears the focus record.

## Category index

Use this quick index to jump directly to a widget section.

| Category | Widgets |
|---|---|
| Core layout | [Window](#window), [Container](#container), [GroupBox](#groupbox), [Tabs](#tabs), [SplitPane](#splitpane), [Separator](#separator) |
| Text and actions | [Label](#label), [Button](#button), [LinkLabel](#linklabel), [TextInput](#textinput), [TextArea](#textarea) |
| Choice and value controls | [Checkbox](#checkbox), [RadioButton](#radiobutton), [ComboBox](#combobox), [Slider](#slider), [SpinBox](#spinbox), [ProgressBar](#progressbar), [DatePicker](#datepicker) |
| Data and views | [DataList](#datalist), [DataGrid](#datagrid), [ListView](#listview), [TreeView](#treeview), [Image](#image), [Canvas](#canvas) |
| Dialogs and graphics | [FileChooserDialog](#filechooserdialog), [AlertDialog](#alertdialog), [VulkanCanvas](#vulkancanvas) |

## Widget details

### Window

- Kind: `WidgetKind::Window`
- Purpose: top-level native app window.
- Key options:
  - `text`: window title.
  - `size`, `position`, `background_color`.
- Common APIs:
  - `Ui::show(window_id)`
  - `Ui::on_window_close(window_id, callback)`
  - `Ui::on_window_resize(window_id, callback)`
  - `Ui::attach_menu_to_window(window_id, menu_id)`
  - `Ui::attach_context_menu(widget_id, menu_id)` — right-click popup menu on any widget (Mock/GTK/Win32); selections emit `UiEvent::MenuItemSelected`
  - `Ui::set_row_drag(widget_id, source, target)` — row drag-source/drop-target on `ListView`/`DataList`/`DataGrid`/`TreeView`; drags emit `UiEvent::DragStarted`, drops emit `UiEvent::Dropped`
  - `Ui::show_confirm_dialog(title, message) -> token` — modal Yes/No dialog; the answer arrives as `UiEvent::DialogResponse { token, confirmed }`
  - `Ui::reparent(widget_id, new_parent)` — moves a widget under another parent without destroying it (self- and cycle-parenting are rejected)
- Events:
  - `UiEvent::WindowClosed`
  - `UiEvent::WindowResized`
- Example: `examples/gui_widget_window.rs`
- Screenshot: `docs/screenshots/widgets/gui_widget_window.png`

![Window](screenshots/widgets/gui_widget_window.png)

### Container

- Kind: `WidgetKind::Container`
- Purpose: generic parent layout container.
- Key options:
  - `container_direction` (`Vertical`/`Horizontal`, defaults vertical on `WidgetSpec::new`).
  - `container_scroll_vertical`, `container_scroll_horizontal`.
- Common APIs:
  - `Ui::set_container_direction(...)`
  - `Ui::set_container_scroll(...)`
  - `Ui::attach(parent, child)`
- Events: none container-specific.
- Example: `examples/gui_widget_container.rs`
- Screenshot: `docs/screenshots/widgets/gui_widget_container.png`

![Container](screenshots/widgets/gui_widget_container.png)

### Label

- Kind: `WidgetKind::Label`
- Purpose: display non-editable text.
- Key options: `text`, `size`, `position`, `background_color`.
- Common APIs: `Ui::set_text(...)`.
- Events: none label-specific.
- Example: `examples/gui_widget_label.rs`
- Screenshot: `docs/screenshots/widgets/gui_widget_label.png`

![Label](screenshots/widgets/gui_widget_label.png)

### Button

- Kind: `WidgetKind::Button`
- Purpose: clickable action control.
- Key options: `text`, `size`, `position`, `background_color`.
- Common APIs: `Ui::set_text(...)`.
- Events: `UiEvent::Clicked`.
- Example: `examples/gui_widget_button.rs`
- Screenshot: `docs/screenshots/widgets/gui_widget_button.png`

![Button](screenshots/widgets/gui_widget_button.png)

### RadioButton

- Kind: `WidgetKind::RadioButton`
- Purpose: toggleable option selector (radio-style semantics by backend).
- Key options:
  - `text`
  - `checked`
  - optional metadata `group_name` (for grouping semantics).
- Common APIs: `Ui::set_checked(...)`, `Ui::set_text(...)`.
- Events: `UiEvent::Toggled`.
- Example: `examples/gui_widget_radio_button.rs`
- Screenshot: `docs/screenshots/widgets/gui_widget_radio_button.png`

![RadioButton](screenshots/widgets/gui_widget_radio_button.png)

### Slider

- Kind: `WidgetKind::Slider`
- Purpose: continuous/discrete numeric value control.
- Key options:
  - `value`
  - `range` (`min`, `max`)
  - `step`
- Common APIs:
  - `Ui::set_value(...)`
  - `Ui::set_range(...)`
  - `Ui::set_step(...)`
- Events: `UiEvent::ValueChanged`.
- Example: `examples/gui_widget_slider.rs`
- Screenshot: `docs/screenshots/widgets/gui_widget_slider.png`

![Slider](screenshots/widgets/gui_widget_slider.png)

### SpinBox

- Kind: `WidgetKind::SpinBox`
- Purpose: numeric input with increment/decrement semantics.
- Key options: `value`, `range`, `step`.
- Common APIs: `Ui::set_value(...)`, `Ui::set_range(...)`, `Ui::set_step(...)`.
- Events: `UiEvent::ValueChanged`.
- Example: `examples/gui_widget_spin_box.rs`
- Screenshot: `docs/screenshots/widgets/gui_widget_spin_box.png`

![SpinBox](screenshots/widgets/gui_widget_spin_box.png)

### Separator

- Kind: `WidgetKind::Separator`
- Purpose: visual divider between sections.
- Key options: `size`, `position`, `background_color`.
- Common APIs: standard sizing/positioning.
- Events: none separator-specific.
- Example: `examples/gui_widget_separator.rs`
- Screenshot: `docs/screenshots/widgets/gui_widget_separator.png`

![Separator](screenshots/widgets/gui_widget_separator.png)

### GroupBox

- Kind: `WidgetKind::GroupBox`
- Purpose: framed container for related controls.
- Key options:
  - `text` (title)
  - `container_direction`
  - `container_scroll_vertical`, `container_scroll_horizontal`
- Common APIs:
  - `Ui::set_container_direction(...)`
  - `Ui::set_container_scroll(...)`
  - `Ui::attach(group_box, child)`
- Events: none group-box-specific.
- Example: `examples/gui_widget_group_box.rs`
- Screenshot: `docs/screenshots/widgets/gui_widget_group_box.png`

![GroupBox](screenshots/widgets/gui_widget_group_box.png)

### Tabs

- Kind: `WidgetKind::Tabs`
- Purpose: multi-page content host.
- Key options:
  - `selected_index`
  - optional metadata `tab_items`.
- Common APIs:
  - `Ui::set_selected_index(...)`
  - `Ui::attach(tabs, child_page_widget)`
- Events: `UiEvent::SelectionChanged`.
- Example: `examples/gui_widget_tabs.rs`
- Screenshot: `docs/screenshots/widgets/gui_widget_tabs.png`

![Tabs](screenshots/widgets/gui_widget_tabs.png)

### Image

- Kind: `WidgetKind::Image`
- Purpose: render image/media source by path/URI depending on backend support.
- Key options: `image_source`.
- Common APIs: `Ui::set_image_source(...)`.
- Events: none image-specific.
- Example: `examples/gui_widget_image.rs`
- Screenshot: `docs/screenshots/widgets/gui_widget_image.png`

![Image](screenshots/widgets/gui_widget_image.png)

### DatePicker

- Kind: `WidgetKind::DatePicker`
- Purpose: date input (shared API uses ISO date string).
- Key options: `date_value` (`YYYY-MM-DD`).
- Common APIs: `Ui::set_date_value(...)`.
- Events: `UiEvent::DateChanged`.
- Example: `examples/gui_widget_date_picker.rs`
- Screenshot: `docs/screenshots/widgets/gui_widget_date_picker.png`

![DatePicker](screenshots/widgets/gui_widget_date_picker.png)

### LinkLabel

- Kind: `WidgetKind::LinkLabel`
- Purpose: clickable hyperlink label/button.
- Key options:
  - `text` (display label)
  - `link_url` (target URL)
- Common APIs: `Ui::set_link_url(...)`, `Ui::set_text(...)`.
- Events: `UiEvent::LinkActivated`.
- Example: `examples/gui_widget_link_label.rs`
- Screenshot: `docs/screenshots/widgets/gui_widget_link_label.png`

![LinkLabel](screenshots/widgets/gui_widget_link_label.png)

### ListView

- Kind: `WidgetKind::ListView`
- Purpose: list-style selectable items.
- Key options:
  - `data_list_items`
  - `selected_index`
- Common APIs:
  - `Ui::set_data_list_items(...)`
  - `Ui::set_selected_index(...)`
  - `Ui::copy_to_clipboard(...)`, `Ui::paste_from_clipboard(...)`
- Events: `UiEvent::SelectionChanged`, `UiEvent::MultiSelectionChanged` (after `Ui::set_selected_indices(...)`), `UiEvent::Activated` (double-click).
- Example: `examples/gui_widget_list_view.rs`
- Screenshot: pending native capture (`docs/screenshots/widgets/gui_widget_list_view.png` is not committed yet)

### TreeView

- Kind: `WidgetKind::TreeView`
- Purpose: hierarchical/tree-like content. First cut renders the tree as selectable indented rows (single-select); expansion is app-driven by re-populating the items.
- Key options:
  - `tree_items` (`TreeItem { label, children }`)
- Common APIs:
  - `Ui::set_tree_items(...)`
- Events: `UiEvent::SelectionChanged` with `index` (row position) and `selected` (row text); `UiEvent::MultiSelectionChanged` after `Ui::set_selected_indices(...)`; `UiEvent::Activated` (double-click).
- Example: `examples/gui_widget_tree_view.rs`
- Screenshot: `docs/screenshots/widgets/gui_widget_tree_view.png`

![TreeView](screenshots/widgets/gui_widget_tree_view.png)

### SplitPane

- Kind: `WidgetKind::SplitPane`
- Purpose: two-pane split container.
- Key options:
  - `container_direction`
  - optional metadata `split_ratio` (`0..=100`)
- Common APIs:
  - `Ui::set_container_direction(...)`
  - `Ui::attach(split_pane, child)` (first attached child becomes one pane, second child becomes other pane).
- Events: none split-pane-specific.
- Example: `examples/gui_widget_split_pane.rs`
- Screenshot: `docs/screenshots/widgets/gui_widget_split_pane.png`

![SplitPane](screenshots/widgets/gui_widget_split_pane.png)

### FileChooserDialog

- Kind: `WidgetKind::FileChooserDialog`
- Purpose: open native system file picker from a widget button.
- Key options: `text` (button label), `size`.
- Common APIs: `Ui::set_text(...)`.
- Events: `UiEvent::SelectionChanged` (`Some(path)` on choose, `None` on cancel).
- Example: `examples/gui_widget_file_chooser_dialog.rs`
- Screenshot: `docs/screenshots/widgets/gui_widget_file_chooser_dialog.png`

![FileChooserDialog](screenshots/widgets/gui_widget_file_chooser_dialog.png)

### AlertDialog

- Kind: `WidgetKind::AlertDialog`
- Purpose: native info/warning/error alert dialog trigger.
- Key options:
  - `text` (dialog message/button label semantics by backend)
  - `alert_level` (`Info`, `Warning`, `Error`, defaults to `Info`)
- Common APIs: `Ui::set_alert_level(...)`, `Ui::set_text(...)`.
- Events: no dedicated alert event; click triggers native dialog.
- Example: `examples/gui_widget_alert_dialog.rs`
- Screenshot: `docs/screenshots/widgets/gui_widget_alert_dialog.png`

![AlertDialog](screenshots/widgets/gui_widget_alert_dialog.png)

### TextInput

- Kind: `WidgetKind::TextInput`
- Purpose: single-line text entry.
- Key options: `text`.
- Common APIs: `Ui::set_text(...)`.
- Events: `UiEvent::TextChanged`.
- Example: `examples/gui_widget_text_input.rs`
- Screenshot: `docs/screenshots/widgets/gui_widget_text_input.png`

![TextInput](screenshots/widgets/gui_widget_text_input.png)

### TextArea

- Kind: `WidgetKind::TextArea`
- Purpose: multiline text editing/display.
- Key options: `text`.
- Common APIs: `Ui::set_text(...)`.
- Events: `UiEvent::TextChanged`.
- Example: `examples/gui_widget_text_area.rs`
- Screenshot: `docs/screenshots/widgets/gui_widget_text_area.png`

![TextArea](screenshots/widgets/gui_widget_text_area.png)

### VulkanCanvas

- Kind: `WidgetKind::VulkanCanvas`
- Purpose: native drawable host for Vulkan rendering.
- Key options: `size`, `position`.
- Common APIs:
  - `Ui::vulkan_canvas_handle(...)`
  - `Ui::draw_demo_cube(...)`
- Events: none canvas-specific.
- Example: `examples/gui_widget_vulkan_canvas.rs`
- Screenshot: pending native capture (`docs/screenshots/widgets/gui_widget_vulkan_canvas.png` is not committed yet)

### Checkbox

- Kind: `WidgetKind::Checkbox`
- Purpose: boolean on/off toggle.
- Key options: `text`, `checked`.
- Common APIs: `Ui::set_checked(...)`, `Ui::set_text(...)`.
- Events: `UiEvent::Toggled`.
- Example: `examples/gui_widget_checkbox.rs`
- Screenshot: `docs/screenshots/widgets/gui_widget_checkbox.png`

![Checkbox](screenshots/widgets/gui_widget_checkbox.png)

### ComboBox

- Kind: `WidgetKind::ComboBox`
- Purpose: select one option from a drop-down list.
- Key options:
  - `text` can carry option source in examples (`Option A|Option B|...`).
  - `selected_index`.
- Common APIs: `Ui::set_selected_index(...)`, `Ui::set_text(...)`.
- Events: `UiEvent::SelectionChanged`.
- Example: `examples/gui_widget_combo_box.rs`
- Screenshot: `docs/screenshots/widgets/gui_widget_combo_box.png`

![ComboBox](screenshots/widgets/gui_widget_combo_box.png)

### ProgressBar

- Kind: `WidgetKind::ProgressBar`
- Purpose: indicate progress state.
- Key options:
  - `value` (commonly 0..100)
  - `text` parsing is backend-dependent in examples (`"35%"` pattern used in builder/mappings).
- Common APIs: `Ui::set_value(...)`, `Ui::set_text(...)`.
- Events: `UiEvent::ProgressChanged` may be emitted by backend when supported.
- Example: `examples/gui_widget_progress_bar.rs`
- Screenshot: `docs/screenshots/widgets/gui_widget_progress_bar.png`

![ProgressBar](screenshots/widgets/gui_widget_progress_bar.png)

### DataList

- Kind: `WidgetKind::DataList`
- Purpose: list-oriented data display.
- Key options: `data_list_items`, `selected_index`.
- Common APIs:
  - `Ui::set_data_list_items(...)`
  - `Ui::set_selected_index(...)`
  - `Ui::copy_to_clipboard(...)`, `Ui::paste_from_clipboard(...)`
- Events: `UiEvent::SelectionChanged`, `UiEvent::MultiSelectionChanged` (after `Ui::set_selected_indices(...)`), `UiEvent::Activated` (double-click).
- Example: `examples/gui_widget_data_list.rs`
- Screenshot: `docs/screenshots/widgets/gui_widget_data_list.png`

![DataList](screenshots/widgets/gui_widget_data_list.png)

### DataGrid

- Kind: `WidgetKind::DataGrid`
- Purpose: tabular row/column data display.
- Key options: `data_grid_rows`.
- Common APIs:
  - `Ui::set_data_grid_rows(...)`
  - `Ui::copy_to_clipboard(...)`, `Ui::paste_from_clipboard(...)`
- Events: `UiEvent::SelectionChanged` (click a line — `index` = row position, `selected` = first column) and `UiEvent::Activated` (double-click a line).
- Example: `examples/gui_widget_data_grid.rs`
- Screenshot: `docs/screenshots/widgets/gui_widget_data_grid.png`

![DataGrid](screenshots/widgets/gui_widget_data_grid.png)

### Canvas

- Kind: `WidgetKind::Canvas`
- Purpose: retained custom-drawing surface for editor overlays, diagrams, and application scenes.
- Key options: `CanvasScene { logical_width, logical_height, primitives }`.
- Primitive types: `Rect`, `Line`, `Text`, and `Image` placeholders.
- Common APIs: `Ui::set_canvas_scene(...)`.
- Events: `PointerDown`, `PointerMove`, `PointerUp`, `KeyDown`, and `KeyUp`.
- Example consumer: `examples/gui_wysiwyg_editor.rs`.
- Backend coverage: Mock stores the scene; GTK draws it through Cairo (a backend-injected white background and grid are scheduled for removal in B-202); Win32 replays Rect/Line/Text through GDI when painting, invalidates on scene replacement and resize, and returns a typed `UnsupportedWidget("canvas_image")` for scenes containing `Image` primitives; Cocoa replays Rect/Line/Text/Image through the `NGRSCanvasView` `drawRect:` override (B-191).

## Related examples and docs

- Composite baseline: `examples/gui_multi_widget.rs`
- Styling showcase: `examples/gui_widget_background_colors.rs`
- Menu flow: `examples/gui_menu_example.rs`
- Event polling flow: `examples/gui_event_dispatch.rs`
- App template (kanban board): `examples/gui_todo_board.rs` (+ `examples/mock_todo_board.rs`)
- Tutorial: `docs/tutorial.md`
- Screenshot gallery: `docs/widget-screenshot-gallery.md`
- Screenshot automation script: `scripts/capture_gui_widget_screenshots.sh`
- Documentation map: `docs/README.md`
