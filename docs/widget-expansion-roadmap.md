# Widget Expansion Roadmap (Doc-First)

This document defines proposed shared widget abstractions that GTK4 and Win32 have in common, with implementation constraints, API/event expectations, and required example/test coverage.

Use this as the source of truth before implementing each new widget.

## Goals

- Keep the shared API small and portable.
- Prefer widgets that map cleanly to both GTK4 and Win32 common controls.
- Define behavior and test expectations before writing backend code.

## Priority tiers

### Tier 1 (recommended next)

- `RadioButton` / option groups
- `Slider`
- `SpinBox`
- `Tabs`

### Tier 2 (good additions)

- `Separator`
- `GroupBox` / `Frame`
- `Image`
- `DatePicker`
- `LinkLabel`

### Tier 3 (higher complexity)

- `ListView` (columned)
- `TreeView`
- `SplitPane`

---

## Proposed shared model additions

### `WidgetKind` candidates

- `RadioButton`
- `Slider`
- `SpinBox`
- `Separator`
- `GroupBox`
- `Tabs`
- `Image`
- `DatePicker`
- `LinkLabel`
- `ListView`
- `TreeView`
- `SplitPane`

### Shared metadata candidates (`WidgetSpec`)

- `checked: Option<bool>` (radio state)
- `range: Option<(f64, f64)>` (slider/spin min/max)
- `step: Option<f64>` (slider/spin step)
- `value: Option<f64>` (slider/spin current value)
- `group_name: Option<String>` (radio grouping)
- `tab_items: Vec<String>` (tab labels)
- `selected_index: Option<usize>` (tabs/list/tree selection)
- `image_source: Option<String>` (file path/URI)
- `date_value: Option<String>` (ISO date, e.g. `YYYY-MM-DD`)
- `link_url: Option<String>` (hyperlink target)
- `split_orientation: Option<ContainerDirection>` + `split_ratio: Option<f64>`

Prefer incremental additions per widget family, not all at once.

### Shared API candidates (`Ui`)

- `set_value(widget_id, value: f64)`
- `set_range(widget_id, min: f64, max: f64)`
- `set_step(widget_id, step: f64)`
- `set_selected_index(widget_id, index: usize)`
- `set_checked(widget_id, checked: bool)` (already exists; should support `RadioButton`)
- `set_image_source(widget_id, source: &str)`
- `set_date_value(widget_id, iso_date: &str)`
- `set_link_url(widget_id, url: &str)`

Define only APIs needed by the widget being implemented in the current milestone.

---

## Event model candidates (`UiEvent`)

- `ValueChanged { widget_id: WidgetId, value: f64 }` (slider/spin)
- `SelectionChanged { ... }` (reuse where possible for tabs/list/tree)
- `DateChanged { widget_id: WidgetId, iso_date: String }` (date picker)
- `LinkActivated { widget_id: WidgetId, url: String }` (link label)
- `Toggled { ... }` (reuse for radio/checked controls)

Prefer reusing existing events (`SelectionChanged`, `Toggled`) when semantics match.

---

## Editor (WYSIWYG) support additions

Proposed library additions backing `prd.md` (GH-035) and the WYSIWYG editor (`docs/wysiwyg-editor-design.md`). The design doc is the source of truth for the editor; implement these with Mock + GTK + Win32 parity before editor code consumes them.

### `WidgetKind` candidates

- `Canvas` (retained draw-list surface for app-drawn scenes)

### Shared API candidates (`Ui` / `Backend`)

- `set_canvas_scene(widget_id, &CanvasScene)` — replaces the canvas draw list (`CanvasPrimitive::{Rect, Line, Text, Image}`)
- `remove_widget(widget_id)` — destroy a widget and detach it from its parent
- `reparent(widget_id, new_parent)` — detach and re-attach a child

### Event model candidates (`UiEvent`)

- `PointerDown { widget_id, x, y, button }`
- `PointerMove { widget_id, x, y }`
- `PointerUp { widget_id, x, y, button }`
- `KeyDown { widget_id, key, ctrl, shift, alt }`
- `KeyUp { widget_id, key, ctrl, shift, alt }`

Scoped to `Canvas` in v1, with pointer capture from down to up; Mock gains `mock_send_pointer_event` / `mock_send_key_event` injection helpers. These events are also the foundation for M13 drag-and-drop and the file-manager context-menu work, so keep them generic.

### Metadata serde derives

- `WidgetKind`, `ContainerDirection`, `AlertLevel`, and `Color` gain `Serialize`/`Deserialize` derives (additive; `WidgetSpec` stays non-serde).

---

## Per-widget design notes

## 1) `RadioButton`

**GTK4 mapping**
- `gtk::CheckButton` grouped with `set_group(...)`.

**Win32 mapping**
- `BUTTON` with radio styles and group semantics.

**Shared behavior**
- Mutual exclusivity by `group_name` (or parent container fallback).
- Emits `Toggled` when selected state changes.

**Example plan**
- `examples/gui_widget_radio_button.rs`
- `examples/mock_widget_radio_button.rs`

**Test plan**
- Unit: group metadata and default state.
- Mock functional: selecting one clears prior selected in same group.

## 2) `Slider`

**GTK4 mapping**
- `gtk::Scale` with orientation and adjustment.

**Win32 mapping**
- Trackbar control.

**Shared behavior**
- Numeric range + step + value.
- Emits `ValueChanged`.

**Example plan**
- `examples/gui_widget_slider.rs`
- `examples/mock_widget_slider.rs`

**Test plan**
- Unit: range/value clamping.
- Mock functional: set/get value semantics + event emission.

## 3) `SpinBox`

**GTK4 mapping**
- `gtk::SpinButton`.

**Win32 mapping**
- Up-down control paired with edit behavior.

**Shared behavior**
- Same numeric API as slider (`range`, `step`, `value`).
- Emits `ValueChanged`.

**Example plan**
- `examples/gui_widget_spin_box.rs`
- `examples/mock_widget_spin_box.rs`

**Test plan**
- Unit: parsing, clamping, step rounding.
- Mock functional: value edits and event consistency.

## 4) `Separator`

**GTK4 mapping**
- `gtk::Separator`.

**Win32 mapping**
- Lightweight static line/separator rendering.

**Shared behavior**
- Visual divider only; no interactive events.

**Example plan**
- Included in `gui_multi_widget` and `mock_demo` after implementation.

**Test plan**
- Unit: abstraction list presence and creation behavior.

## 5) `GroupBox`

**GTK4 mapping**
- `gtk::Frame` with optional label.

**Win32 mapping**
- `BUTTON` with group box style.

**Shared behavior**
- Container-like parent for grouped settings.
- Optional title text.

**Example plan**
- `examples/gui_widget_group_box.rs`
- `examples/mock_widget_group_box.rs`

**Test plan**
- Unit: parent/child validation.
- Mock functional: layout tree integration.

## 6) `Tabs`

**GTK4 mapping**
- `gtk::Notebook`.

**Win32 mapping**
- Tab control.

**Shared behavior**
- Tab labels list + selected index.
- Emits `SelectionChanged` with selected label/index mapping.

**Example plan**
- `examples/gui_widget_tabs.rs`
- `examples/mock_widget_tabs.rs`

**Test plan**
- Unit: selected index bounds.
- Mock functional: tab switching events.

## 7) `Image`

**GTK4 mapping**
- `gtk::Picture` or `gtk::Image`.

**Win32 mapping**
- Static image control (bitmap/icon) via path loading.

**Shared behavior**
- Source path/URI and scaling policy.
- No default interactive events.

**Example plan**
- `examples/gui_widget_image.rs`
- `examples/mock_widget_image.rs`

**Test plan**
- Unit: source metadata behavior.
- Mock functional: API acceptance and updates.

## 8) `DatePicker`

**GTK4 mapping**
- Date chooser/calendar control.

**Win32 mapping**
- Date-time picker control.

**Shared behavior**
- ISO date format in shared API.
- Emits `DateChanged`.

**Example plan**
- `examples/gui_widget_date_picker.rs`
- `examples/mock_widget_date_picker.rs`

**Test plan**
- Unit: ISO validation/normalization.
- Mock functional: set date + changed event.

## 9) `LinkLabel`

**GTK4 mapping**
- `gtk::LinkButton`.

**Win32 mapping**
- SysLink/static hyperlink behavior.

**Shared behavior**
- Display text + URL.
- Emits `LinkActivated`.

**Example plan**
- `examples/gui_widget_link_label.rs`
- `examples/mock_widget_link_label.rs`

**Test plan**
- Unit: URL metadata and validation behavior.
- Mock functional: activation event mapping.

## 10) `ListView` (columned)

**GTK4 mapping**
- Column view/list model stack.

**Win32 mapping**
- List view in report mode.

**Shared behavior**
- Column headers + row data + single/multi select mode.

**Example plan**
- `examples/gui_widget_list_view.rs`
- `examples/mock_widget_list_view.rs`

**Test plan**
- Unit: data model metadata.
- Mock functional: selection behavior and updates.

## 11) `TreeView`

**GTK4 mapping**
- Tree list model + tree expander.

**Win32 mapping**
- Tree view control.

**Shared behavior**
- Hierarchical nodes + expand/collapse + selection.

**Example plan**
- `examples/gui_widget_tree_view.rs`
- `examples/mock_widget_tree_view.rs`

**Test plan**
- Unit: node structure metadata.
- Mock functional: expand/select events.

## 12) `SplitPane`

**GTK4 mapping**
- `gtk::Paned`.

**Win32 mapping**
- Custom splitter behavior (higher implementation effort).

**Shared behavior**
- Two panes + orientation + split ratio.
- Optional ratio-changed event.

**Example plan**
- `examples/gui_widget_split_pane.rs`
- `examples/mock_widget_split_pane.rs`

**Test plan**
- Unit: ratio clamping and orientation metadata.
- Mock functional: child layout behavior around split ratio.

---

## Implementation order and gating

Implement in this order unless project priorities change:

1. `RadioButton`
2. `Slider`
3. `SpinBox`
4. `Tabs`
5. `Separator`
6. `GroupBox`
7. `Image`
8. `DatePicker`
9. `LinkLabel`
10. `ListView`
11. `TreeView`
12. `SplitPane`

For each widget, complete this gate before marking done:

1. Shared model/API docs updated (`README`, `tutorial`, this roadmap).
2. Mock backend behavior implemented.
3. GTK and Win32 backend behavior implemented.
4. Per-widget native + mock examples added.
5. Unit/functional tests added.
6. Release checklist and changelog updated.

## Known cross-platform caveats

- Some Win32 controls require composing multiple native controls for parity (`SpinBox`, complex date/link variants).
- `SplitPane` may need custom logic on Win32; keep API minimal initially.
- `TreeView`/`ListView` parity may require reduced first-cut feature scope (single select, no virtual mode).

## MVP recommendation

If scope is constrained, implement only:

- `RadioButton`
- `Slider`
- `SpinBox`
- `Tabs`

Then reassess usage and parity gaps before Tier 2/3.
