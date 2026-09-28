# Appendix B — The UiEvent Catalog

Every variant of `UiEvent` at the tracked version, with producer, payload meaning,
and the chapter that teaches it in context. Ordering contracts and processing rules:
Chapter 9. (Internal variant `TasksPending` is listed for completeness and is
**never returned to application code**.)

## Interaction values

| Variant | Fields | Produced by |
|---|---|---|
| `Clicked` | `widget_id` | Button, LinkLabel, FileChooserDialog, AlertDialog; synthesized by `Ui::activate` |
| `Toggled` | `widget_id`, `checked` | Checkbox, RadioButton |
| `TextChanged` | `widget_id`, `text` | TextInput, TextArea (per edit, incl. IME commits) |
| `TextSubmitted` | `widget_id`, `text` | TextInput (Enter) |
| `ValueChanged` | `widget_id`, `value` | Slider, SpinBox |
| `ProgressChanged` | `widget_id`, `value` (f64) | ProgressBar |
| `DateChanged` | `widget_id`, `iso_date` (`YYYY-MM-DD`) | DatePicker |
| `LinkActivated` | `widget_id`, `url` | LinkLabel |

## Toolbar

| Variant | Fields | Produced by |
|---|---|---|
| `ToolActivated` | `widget_id`, `tool_id` | Toolbar plain tools (a click produces exactly one of activated/toggled/dropdown) |
| `ToolToggled` | `widget_id`, `tool_id`, `checked` | Toolbar checkable tools — one event per changed tool, so a radio switch reports the uncheck and the check. Programmatic `set_tool_state` never emits it |
| `ToolDropdown` | `widget_id`, `tool_id` | Toolbar dropdown tools; the menu itself stays app-composed |
| `ToolHovered` | `widget_id`, `tool_id: Option<ToolId>` | Toolbar hot-item tracking where the lane reports it (capability-gated) |
| `ToolContext` | `widget_id`, `tool_id` | Toolbar right-click (context request) |

## Selection

| Variant | Fields | Produced by |
|---|---|---|
| `SelectionChanged` | `widget_id`, `selected: Option<String>`, `index: Option<usize>` | ListView, DataList, TreeView, Tabs, ComboBox, FileChooserDialog. **Prefer `index`** — titles are not unique |
| `MultiSelectionChanged` | `widget_id`, `indices: Vec<usize>` | List/Tree widgets in multi-select mode |
| `Activated` | `widget_id`, `index: Option<usize>` | Row widgets, DataGrid lines (double-click) |
| `GridCellClicked` | `widget_id`, `row`, `col` | DataGrid |
| `GridSelectionChanged` | `widget_id`, `selected_ranges: Vec<(usize, usize)>` | DataGrid |
| `GridCellEditingStarted` / `GridCellEditingFinished` | `widget_id`, `row`, `col`, (`new_value` on finish) | DataGrid |

## Menus and lifecycle

| Variant | Fields | Produced by |
|---|---|---|
| `MenuItemSelected` | `menu_id`, `item_id` | Menu bar, context menus, accelerators |
| `WindowResized` | `widget_id`, `width`, `height` | Windows (auto-recompute for a registered layout root) |
| `WindowClosed` | `widget_id` | Windows |
| `CloseRequested` | `widget_id` | Guarded windows only (`set_close_guard`) |
| `DialogResponse` | `token: u64`, `confirmed: bool` | Answers to `Ui::show_confirm_dialog` |

## Drag and drop

| Variant | Fields | Produced by |
|---|---|---|
| `DragStarted` | `widget_id`, `indices` | Drag-enabled row widgets |
| `Dropped` | `widget_id`, `target_index`, `source_indices` | Drop-target widgets |
| `FilesDropped` | `widget_id`, `paths: Vec<String>` | File drop targets (`set_file_drop_target`) — external OS drops |

## Pointer and keyboard

| Variant | Fields | Produced by |
|---|---|---|
| `PointerDown` / `PointerUp` | `widget_id`, `x`, `y`, `button` | Canvas |
| `PointerMove` | `widget_id`, `x`, `y` | Canvas |
| `KeyDown` / `KeyUp` | `widget_id`, `key`, `ctrl`, `shift`, `alt` | Focused widgets |
| `Char` | `widget_id`, `text` | Focused widgets — committed text (keys and IME) |
| `CompositionChanged` | `widget_id`, `text: Option<String>` | IME-active widgets — preedit bracketing |

## Focus, theme, tasks

| Variant | Fields | Produced by |
|---|---|---|
| `FocusChanged` | `widget_id`, `focused` | Programmatic focus and native transitions (per lane, `B-224`) |
| `ThemeChanged` | `mode` | Backends with system-theme change events (informational) |
| `TasksPending` | — | Wake hook marker; consumed by `Ui` (internal) |
| `Task(TaskEvent)` | `Progress`/`Finished`/`Failed` per task | `UiProxy` lifecycle posts |

## Ordering contracts (summary)

- Text strokes: `KeyDown` → `Char` → `KeyUp`.
- Accelerator-claimed strokes: `MenuItemSelected` instead of `KeyDown`/`Char`;
  **`KeyUp` still delivered**.
- IME: commit (`Char`) and composition end (`None`) are independent; their relative
  order is platform-defined.
- Per-event processing: task commands → layout recompute → focus bookkeeping →
  registered callbacks → your handler.

*Sources:* `src/events.rs`, `src/ui.rs`, `src/async_ui.rs`, `docs/reference/widget-reference.md`.

**See also:** Chapter 9 (events in context), Chapter 15 (task events and the
proxy).
