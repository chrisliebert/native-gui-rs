# Widget Expansion Roadmap (Doc-First)

**Spreadsheet selection (B-814, 2026-10-03).** Reuse `GridCellClicked`,
`GridSelectionChanged` and `set_data_grid_selection`: GTK4/Win32 grids support
click, Shift-click rectangular extension, Ctrl-click toggling and pointer-drag
selection. The spreadsheet status line lists cell addresses (a compact range
for rectangles) and the unique selected-cell count. Copy exports selected cells
as quoted TSV, preserving gaps inside the selection's bounding rectangle.
Cocoa's row-only selection remains a separate capability limitation. (Doc-First)

This document defines proposed shared widget abstractions for native desktop platforms (Win32, GTK4, Cocoa), with implementation constraints, API/event expectations, and required example/test coverage.

Use this as the source of truth before implementing each new widget.

## Portable capability foundations (CAP-008/009/010, wave 29)

The following phases shipped on 2026-10-07 as additive core/Mock contracts, not new native widget
kinds or a claim of desktop parity:

- B-1026 implements CAP-008 window options and capability vocabulary, validated
  `Ui::set_window_options`, popup-session dismissal and typed native refusals.
  Mock simulates the lifecycle; native options application remains B-573.
- B-1027 implements CAP-009 bounded text/custom-MIME payloads (8 MiB),
  accepted-kind/drop-effect options and exactly-once drag sessions on Mock.
  Existing row/file event shapes stay unchanged. Native bridges and typed
  preview-image resources remain B-575; no path string substitutes for a handle.
- B-1028 implements CAP-010 deterministic Mock virtual time, deadline/ID order,
  coalesced timer fires, cancellation and widget hide/remove policy. Native
  timers, motion and animated-image resources remain B-576.

Native follow-ons are B-1046 (windows), B-1047 (MIME drags) and B-1049
(timers). B-1048 owns the shared typed image-resource prerequisite; B-1050 and
B-1051 own Mock motion and pre-decoded animated-image playback. Those phases
are still open; completing the foundations did not close their parent epics.

The next bounded portable turn is B-1048 then B-1050. B-1048 reuses one
`ImageResourceId` identity for CAP-009 preview and CAP-010 frame pixels, owned
by `Ui` and loaded from validated in-memory RGBA `ImageData`; allocation,
lookup, release and provider refusals must be deterministic on Mock. No codec,
filesystem-path substitute or native provider is implied. B-1050 adds only
`MotionId`/`MotionSpec` and linear progress/finish/cancel behavior on Mock's
virtual clock, following the CAP-010 decision. Native motion remains typed-
unsupported, and neither turn ships animated-image playback.

The owning decision records define validation and acceptance. Unsupported
native phases return named `UnsupportedCapability` errors and do not set
capability flags until they have lane evidence.

## Goals

**Declarative window dimensions (B-1059, shared slice of B-1055).** A Window
node with two explicit length dimensions must forward its rounded positive
logical-pixel size through `Ui::set_size` before presentation, not only set
layout style. Reject non-finite, non-positive or out-of-range length sizes
before creating widgets. Auto/percentage windows and child flex sizing keep
their existing behavior. CSV workaround cleanup and native capture acceptance
remain in the parent after the showcase scope is released.

- Keep the shared API small and portable.
- Prefer widgets that map cleanly to both GTK4 and Win32 common controls.
- Define behavior and test expectations before writing backend code.
- Focus exclusively on native desktop workstation platforms (Windows, Linux, macOS).

## Priority tiers

GTK bounded-layout remediation (B-744, 2026-10-03) reuses existing container
scroll and DataList size contracts: computed viewports do not propagate
positioned minima into a window's requested bounds, and list wrapping
preserves native parent placement and selection. This adds no shared widget,
property or event; WindowResized reports menu-excluded content allocation.
Native runtime tests cover the named GTK compositions, not desktop parity.

GTK shell controls measurement (B-746) reuses `Backend::natural_size` for Tabs
and Toolbar. Adaptive shells budget their actual native preferred height;
scrolling rows and containers retain their existing unmeasured behavior.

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

### `WidgetKind` candidates for the desktop profile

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

### Label alignment and wrapping (B-805)

`WidgetKind::Label` keeps its existing native control and gains two post-create
properties: `LabelAlignment::{Left, Center, Right}` (default `Left`) and
`LabelWrap::{None, Word, Char, WordChar}` (default `None`). `Ui` setters validate
that the target is a `Label`, update `WidgetSpec`, and apply the same choice to
Mock, GTK4, and Win32. GTK4 maps the modes to `GtkLabel` alignment and Pango
wrapping. Win32 keeps a `STATIC` control, applies its native text alignment, and
uses measured GDI line breaks for each active wrap mode; it retains source text
and recomputes those breaks when text, mode, or width changes. Cocoa may use the
backend's typed `UnsupportedCapability` default while that lane remains in
development.

The API must not silently approximate a requested wrap mode. Explicit sizing
constrains the label to its assigned width; `None` disables automatic wrapping
but preserves explicit line breaks, while each wrapping mode follows its named
boundary rule. Tests cover mode persistence across text and size updates and
ensure an unsupported lane leaves the shared spec unchanged.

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

Proposed library additions backing `docs/prds/prd-core.md` (GH-035) and the WYSIWYG editor (`docs/design/wysiwyg-editor-design.md`). The design doc is the source of truth for the editor; implement these with Mock + GTK + Win32 parity before editor code consumes them.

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
- `apps/native-gui-examples/examples/gui_widget_radio_button.rs`
- `apps/native-gui-examples/examples/mock_widget_radio_button.rs`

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
- `apps/native-gui-examples/examples/gui_widget_slider.rs`
- `apps/native-gui-examples/examples/mock_widget_slider.rs`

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
- `apps/native-gui-examples/examples/gui_widget_spin_box.rs`
- `apps/native-gui-examples/examples/mock_widget_spin_box.rs`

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
- `apps/native-gui-examples/examples/gui_widget_group_box.rs`
- `apps/native-gui-examples/examples/mock_widget_group_box.rs`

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

**Page labels (B-349)**
- `Ui::set_tab_items(widget_id, items)` writes `WidgetSpec.tab_items` and forwards to the backend; labels follow attached pages in attach order, and pages without a label keep the generic "Tab" placeholder.
- Mapping: Win32 `TCM_SETITEMW` on the existing strip items plus the label list for pages attached later; GTK `Notebook::set_tab_label_text` with the list consumed at attach time; Cocoa `NSTabViewItem.setLabel:` (creation still builds label-only pages from the spec); Mock stores metadata only.
- Selecting (B-1017): `Ui::set_selected_index(widget_id, index)` takes a real page index. An index at or past `numberOfTabViewItems` stays a silent no-op on every lane — Win32 `TCM_SETCURSEL` and GTK `set_current_page` clamp or ignore it, and Cocoa must ignore it too because AppKit's `selectTabViewItemAtIndex:` raises `NSRangeException`, which cannot unwind into Rust and aborts the process instead of failing one call.

**Example plan**
- `apps/native-gui-examples/examples/gui_widget_tabs.rs`
- `apps/native-gui-examples/examples/mock_widget_tabs.rs`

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
- `apps/native-gui-examples/examples/gui_widget_image.rs`
- `apps/native-gui-examples/examples/mock_widget_image.rs`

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
- `apps/native-gui-examples/examples/gui_widget_date_picker.rs`
- `apps/native-gui-examples/examples/mock_widget_date_picker.rs`

**Test plan**
- Unit: ISO validation/normalization.
- Mock functional: set date + changed event.

## Calendar (CAP-024)

`Calendar` is a month-grid date selector, separate from the ISO-string
`DatePicker`. The shared contract stores selected dates, optional selectable
bounds, the first weekday, and `Single`/`Range`/`Multiple` selection mode.

| Backend | Mapping and supported behavior |
|---|---|
| GTK4 | `GtkCalendar`; selected dates, bounds, first weekday, and all three selection modes; date-selection and visible-month events. |
| Win32 | Not implemented; track the native calendar control and event/setter port separately. |
| Cocoa | Graphical `NSDatePicker`; one selected date, min/max dates, first weekday, and date-selection events. AppKit's standard action reports date-value changes, not month-navigation-only changes; a month-change event is emitted only when a selected date crosses a month. Range/multiple, empty selection, and selection-mode changes that clear the selection remain typed capability refusals. |

**Example and tests**
- `apps/native-gui-examples/examples/gui_widget_calendar.rs` demonstrates the Calendar-specific API; the
  Calendar Planner's `DatePicker` is not a substitute.
- Mock tests cover selected-date state, bounds, first-weekday/mode setters, and
  injected selection/month-navigation events. The Cocoa contract checks that
  supported native setters accept and apply valid values. Runtime VoiceOver
  delivery and GTK/Win32 native coverage require their respective lanes.

## 9) `LinkLabel`

**GTK4 mapping**
- `gtk::LinkButton`.

**Win32 mapping**
- SysLink/static hyperlink behavior.

**Shared behavior**
- Display text + URL.
- Emits `LinkActivated`.

**Example plan**
- `apps/native-gui-examples/examples/gui_widget_link_label.rs`
- `apps/native-gui-examples/examples/mock_widget_link_label.rs`

**Test plan**
- Unit: URL metadata and validation behavior.
- Mock functional: activation event mapping.

## 10) `ListView` (columned)

**Contract decision (2026-09-24, WINWIDGET-010 / B-499).** The shipped `ListView` contract is a
single-column selectable row list: rows are whole strings (`WidgetSpec.data_list_items`), with
single/multi-select, `SelectionChanged`/`MultiSelectionChanged`, double-click `Activated`, row drag,
and clipboard participation. Every lane ships that shape today - Win32 `LISTBOX` with `LBS_NOTIFY`
(the same machinery as `DataList`), GTK4 `gtk::ListBox`, and a single-column `NSTableView` in an
`NSScrollView` on Cocoa (B-200) - and the DX-009 row model treats list rows as one cell. Multi-field
rows are composed into the row string by the application (the file manager's `Type | Size |
Modified` row is the reference).

The columned mapping is no longer deferred: the shared column model landed 2026-09-25
(WINWIDGET-012 / B-528) as the one column vocabulary that the tree-grid (B-166) and
`TreeView` deepening (B-266) designs adopt.

**Shared column model (landed 2026-09-25).** `ColumnSpec` (header title plus an optional
preferred width; a non-positive width means "no lane preference") is the shared column
vocabulary, and cells are plain strings, mirroring `WidgetSpec::data_grid_rows`. The spec
carries `list_columns: Vec<ColumnSpec>` and `list_rows: Vec<Vec<String>>`: row `r`, cell `c`
renders column `c` with the text `list_rows[r][c]`; missing trailing cells render empty and
cells beyond the column count are ignored, and rows are stored exactly as given. The
population API is `Ui::set_list_columns` / `Ui::set_list_rows`, guarded by the
`WidgetProperty::{ListViewColumns, ListViewRows}` rows (`ListView` only). An empty column
list returns the widget to the shipped single-column row contract, where rows come from
`set_data_list_items`; `DataList` stays on that list contract. The Mock lane records the
model (reference semantics, pinned by unit and functional tests); native lanes inherit the
typed `UnsupportedCapability("list_view_columns")` refusal until their mapping lands, so a
columned populate never silently renders flat.

**GTK4 mapping (planned with the column model)**
- Column view/list model stack; tracked as WINWIDGET-012b.

**Win32 mapping (planned with the column model)**
- List view in report mode (`LVS_REPORT` with `LVM_INSERTCOLUMNW`/`LVM_SETITEMTEXTW`);
  tracked as WINWIDGET-012a.

**Cocoa mapping (planned with the column model)**
- Multi-column `NSTableView` (`NSTableColumn` per `ColumnSpec`); tracked as WINWIDGET-012c.

**Shared behavior**
- Column headers + row data + single/multi select mode; single-column rows stay the default
  contract until the columns are populated.

**Example plan**
- `apps/native-gui-examples/examples/gui_widget_list_view.rs`
- `apps/native-gui-examples/examples/mock_widget_list_view.rs`

**Test plan**
- Unit: data model metadata (`ColumnSpec` builders, `list_columns`/`list_rows` round trip,
  `ListView`-only guard).
- Mock functional: selection behavior and updates; columned round trip (B-528).

## 11) `TreeView`

**GTK4 mapping**
- Tree list model + tree expander.

**Win32 mapping**
- Tree view control.

**Shared behavior**
- Hierarchical nodes + expand/collapse + selection.

**Example plan**
- `apps/native-gui-examples/examples/gui_widget_tree_view.rs`
- `apps/native-gui-examples/examples/mock_widget_tree_view.rs`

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
- `apps/native-gui-examples/examples/gui_widget_split_pane.rs`
- `apps/native-gui-examples/examples/mock_widget_split_pane.rs`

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

---

## File manager epic designs (FS-006)

These designs gate Phase 2 (Sprint 2) of the file manager example pair (`docs/prds/prd-file-manager.md`, GH-027/GH-028/GH-030/GH-031). Implement in this order with the same gate as the widgets above (doc → Mock → GTK + Win32 → paired examples/tests → release checklist + changelog).

### 1) `TreeItem` + `Ui::set_tree_items` (GH-027)

`TreeView` exists in `WidgetKind` but has no population API (`WidgetSpec.text` only), so the sidebar folder tree cannot be built yet.

**Shared model additions**

- `WidgetSpec.tree_items: Vec<TreeItem>` metadata.
- `pub struct TreeItem { pub label: String, pub children: Vec<TreeItem> }` — nested, no depth limit; keep it value-oriented so it serializes/compares trivially.

**Shared API additions (`Ui`)**

- `set_tree_items(widget_id, items: &[TreeItem])` — replaces the whole tree content.
- `set_tree_expanded(widget_id, index: usize, expanded: bool)` — flat pre-order index; backends expand/collapse the node.

**Event model**

- Selection reuses `UiEvent::SelectionChanged { selected: Some(label), index: Some(pre_order_index) }`.
- New `UiEvent::TreeExpanded { widget_id, index: usize, expanded: bool }` — emitted when the user expands/collapses a node; the app lazy-loads children by re-calling `set_tree_items`.

**Backend mappings (first cut delivered by FS-201, backlog B-039)**

- Shared: `TreeItem { label, children }` flattens into indented display rows; selection reuses `UiEvent::SelectionChanged { selected, index }` (single-select rows; expansion is app-driven by re-calling `set_tree_items`).
- GTK4: `gtk::ListBox` with indented label rows (same machinery as `DataList`).
- Win32: `LISTBOX` with `LBS_NOTIFY` (same machinery as `ListView`).
- Mock: stores the `tree_items` metadata.

**Later upgrade (optional)**: replace the indented rows with true native trees (`gtk::TreeView` + `gtk::TreeStore`, Win32 `SysTreeView32` with `TVM_INSERTITEM`/`TVM_EXPAND`) and add `Ui::set_tree_expanded` + `UiEvent::TreeExpanded { widget_id, index, expanded }` for native expand/collapse.

**Coverage**

- Unit: nested model round-trip; Mock functional: populate, select by index, expand event, lazy reload.
- Example pair: `gui_widget_tree_view` extended (or the file manager tree sidebar) + mock test in `crates/native-gui/tests/functional_flow.rs`.

### 2) Multi-select metadata + event (GH-028)

Bulk copy/move/delete needs selection of several rows. This builds on B-017 (index-carrying `SelectionChanged`).

**Delivered by FS-202 (B-040)**: `WidgetSpec.selected_indices`, `Ui::set_selected_indices`, and `UiEvent::MultiSelectionChanged { indices }` at Mock + GTK (`SelectionMode::Multiple` + `selected_rows_changed`) + Win32 (`LBS_MULTIPLESEL` + `LB_GETSELITEMS` on `LBN_SELCHANGE`) parity.

**Shared model additions**

- `WidgetSpec.selected_indices: Vec<usize>`.

**Shared API additions (`Ui`)**

- `set_selected_indices(widget_id, indices: &[usize])` for `ListView`, `DataList`, `DataGrid`, `TreeView`.

**Event model**

- New `UiEvent::MultiSelectionChanged { widget_id, indices: Vec<usize> }` for multi-select widgets; single-select widgets keep `SelectionChanged`.

**Backend mappings**

- GTK4: `gtk::SelectionMode::Multiple` on the `ListBox`; `selected_rows()` → indices.
- Win32: `LBS_MULTIPLESEL` for list boxes; `LVM_GETSELECTIONMARK`/`LVM_GETNEXTITEM` for list views; `TVS`-style multi-select for tree views.
- Mock: state-managed; tests push the event directly.

**Coverage**

- Mock functional: select several, verify `selected_indices` metadata and the bulk-operation path in the file manager core.

### 3) Context/popup menus (GH-030)

Menus today attach to windows only. Right-click context menus need a per-widget association.

**Shared API additions (`Ui`)**

- `attach_context_menu(widget_id, menu_id)` — reuses the existing `MenuId`/`MenuItemId` machinery; selection callbacks stay `UiEvent::MenuItemSelected`.

**Backend mappings**

- GTK4: `gtk::GestureClick` (button 3) → `gtk::PopoverMenu` popup at pointer.
- Win32: `WM_CONTEXTMENU` → `TrackPopupMenu` with the menu handle already built for the window.
- Mock: records the association; tests assert it and push `MenuItemSelected` events.

**Delivered (B-046, 2026-09-07):** `Backend::attach_context_menu` + `Ui::attach_context_menu` across Mock (association map), GTK (`GestureClick` button 3 → `PopoverMenu::from_model` reusing the menu-bar `gio::Menu`, so items fire the same `app.<action>` `MenuItemSelected` events), and Win32 (menu HMENU stored as an `NATIVE_GUI_CONTEXT_MENU` window prop; `WM_CONTEXTMENU` pops it via `TrackPopupMenuW` with `TPM_RETURNCMD` and bridges the chosen command through `WM_BRIDGED_COMMAND`).

**Coverage**

- Mock functional: attach menu to a list, assert the association; native examples: right-click opens the same actions as the menu bar.

### 4) Drag-and-drop events (GH-031)

Sprint 3 scope: move entries by dragging rows onto folders. Keep the first cut payload-agnostic and app-level.

**Event model**

- `UiEvent::DragStarted { widget_id, indices: Vec<usize> }` — drag began with the selected row indices.
- `UiEvent::Dropped { widget_id, target_index: usize, source_indices: Vec<usize> }` — a row was dropped onto `target_index`; the app performs the move through the core model and refreshes.

**Backend mappings**

- GTK4: `gtk::DragSource` (custom mime `application/x-native-gui-row`) + `gtk::DropTarget` on rows.
- Win32: first cut is in-app only — `LVN_BEGINDRAG` + `WM_LBUTTONUP` hit-testing to compute the target row; OS-level file URI drag (`CF_HDROP`) is a stretch goal behind a later gate.
- Mock: state; tests push the event pair.

**Delivered (B-047, 2026-09-07):** `UiEvent::DragStarted`/`UiEvent::Dropped` + `WidgetSpec.row_drag_source`/`row_drop_target` (+ builders) + `Backend::set_row_drag` + `Ui::set_row_drag` (kind-guarded to `ListView`/`DataList`/`DataGrid`/`TreeView` at the `Ui` layer). Mock stores the flags. GTK: `gtk::DragSource` on the list (prepare serializes the selected row indices as a comma string in a STRING `ContentProvider`; drag-begin emits `DragStarted`) and a per-row `gtk::DropTarget` attached at item population time (each row emits `Dropped` with its own `ListBoxRow::index()` as `target_index` and the deserialized source indices). Win32 first cut: listbox-based — `LBN_DBLCLK` on a drag source picks up `LB_GETSELITEMS` and emits `DragStarted` (stored as the active drag); `WM_LBUTTONUP` bridges to `WM_BRIDGED_DROP` and the backend hit-tests via `LB_ITEMFROMPOINT` to emit `Dropped` on a drop-target widget. OS-level file URI drag (`CF_HDROP`) remains a stretch goal behind a later gate.

**Coverage**

- Mock functional: `DragStarted` → app core moves → `Dropped` refresh; native: drag a row onto a folder row in the file manager.

### 5) Parity gaps discovered while building FS-003/FS-004 (Sprint 1)

- `DataGrid` emits no selection events on any backend (GTK renders it as a read-only `TextView`), so the file manager file list uses `ListView`. Recommendation: extend the B-017 index work to `DataGrid` row selection (tracked as a backlog item) and add an activation/double-click event (`UiEvent::Activated { widget_id, index }` — GTK `row-activated`, Win32 `LBN_DBLCLK`/`NM_DBLCLK`).

**Delivered (B-031, 2026-09-07):** `UiEvent::Activated { widget_id, index }` + `DataGrid` row selection at Mock/GTK/Win32 parity. GTK: `ListBox::connect_row_activated` on `ListView`/`DataList`/`TreeView`; the `DataGrid` `TextView` resolves the clicked line via `window_to_buffer_coords` + `get_iter_at_location` and emits `SelectionChanged` on button release (first-column text + line index) and `Activated` on double-click. Win32: `LBN_DBLCLK` on non-drag-source listboxes emits `Activated` (caret index); the multiline EDIT `DataGrid` is subclassed (`WM_LBUTTONUP`/`WM_LBUTTONDBLCLK` → `EM_CHARFROMPOS`/`EM_LINEFROMCHAR` line index, `EM_GETLINE` first-column text) bridged through `WM_BRIDGED_GRID_SELECT`/`WM_BRIDGED_GRID_ACTIVATE`. Mock: event flows through the dispatch pipeline (unit-tested). The file manager may now switch its file list from `ListView` to `DataGrid` when it wants a shared grid event model.
- `Ui::set_range` accepts only `Slider`/`SpinBox`; copy progress uses percent-based `set_value` on `ProgressBar`, which is sufficient for the example (no library change needed).
- `AlertDialog` is a button-triggered modal without a response event, so prompts/confirms use a create-once dialog window with OK/Cancel (`apps/native-gui-examples/examples/common/file_manager_ops.rs`). Programmatic message boxes with responses could be a later library feature (tracked in the backlog).

**Delivered (B-032, 2026-09-07):** `Ui::show_confirm_dialog(title, message) -> GuiResult<u64>` shows a modal Yes/No dialog and returns a token; the answer arrives as `UiEvent::DialogResponse { token, confirmed }`. Mock records the request (tests push the response); GTK uses a modal `gtk::MessageDialog` (`YesNo`, `Question`, transient for the first window) whose `connect_response` emits the event; Win32 uses blocking `MessageBoxW` (`MB_YESNO | MB_ICONQUESTION`) and queues the response through a new backend `pending_events` queue surfaced by `poll_event`/`wait_event`. The file manager's prompt/confirm flow can migrate to this API when desired.
- GTK `remove` detaches from the parent but does not destroy a top-level window, so the dialog lifecycle is show/hide rather than create/remove.

### 6) Text clipboard API (defense review 2026-09-07, B-052)

- `Ui::copy_to_clipboard` / `Ui::paste_from_clipboard` extended to text widgets (`TextInput`, `TextArea`, `Label`) alongside the data widgets.
- New `Backend` methods `set_clipboard_text(&mut self, text: &str)` and `clipboard_text(&mut self) -> Option<String>` with default no-op / `None` impls so existing backends keep compiling.
  - Mock: in-memory shared buffer (mirrors the `Ui` buffer).
  - GTK: `gtk::gdk::Display::default().clipboard()` — real OS write via `set_text`; real OS read via `read_text_async` driven by a bounded `MainContext::iteration(false)` loop (headless falls back to `None`).
  - Win32: delivered by B-053 (2026-09-07) — `OpenClipboard`/`EmptyClipboard`/`SetClipboardData`/`CloseClipboard` with `CF_UNICODETEXT` and `GlobalAlloc(GMEM_MOVEABLE)`/`GlobalLock` on write; `GetClipboardData`/`GlobalSize`/`GlobalLock`/`GlobalUnlock` on read (null-terminated utf-16). Compile-verified on Windows CI only.
- `Ui` paste prefers the backend's platform clipboard and falls back to the in-memory mirror (Mock parity).
- Coverage: `clipboard_round_trips_text_widgets_and_labels` (ui.rs); the calculator Copy/Paste menu now uses the shared clipboard API.

### 7) Desktop accessibility semantics (CAP-001)

**Scope.** A portable, backend-agnostic description of how each widget should be announced by assistive technology: accessible name, optional description, role, derived state, and the action vocabulary of the role. CAP-001 covers the shared model plus per-backend application and observable evidence; it is not a compliance certification for any platform.

**Shared model (delivered by B-204, 2026-09-12).**

- `AccessibleRole` — 25 portable roles (`window`, `container`, `dialog`, `alert`, `label`, `button`, `checkbox`, `radio`, `slider`, `spinbox`, `progressbar`, `separator`, `group`, `tablist`, `image`, `datepicker`, `link`, `textinput`, `textarea`, `combobox`, `list`, `tree`, `table`, `splitpane`, `canvas`) with a total `AccessibleRole::for_kind` mapping. The match is exhaustive: a new `WidgetKind` fails to compile until its role is chosen.
- `AccessibilitySpec { name, description, role }` — stored per widget as `WidgetSpec.accessibility`; the role is derived from the kind at creation time. Widgets start with no explicit name and fall back to the control's visible text where the platform derives one.
- `AccessibilityState { enabled, checked, selected }` — a derived projection over the shared spec (`AccessibilityState::of`), recomputed at announcement time rather than stored; native bridges compute the same facts from the live widget.
- `AccessibleAction` — `press`, `toggle`, `increment`, `decrement`, `expand`, `collapse`, `open`, `select`, exposed through `AccessibleRole::default_actions` (for example `Button -> [press]`, `CheckBox -> [toggle, press]`, `Tree -> [select, expand, collapse]`).
- Stable identity is the existing `WidgetId`; semantic IDs beyond that are out of scope for the first cut.

**API contract.**

- `Ui::set_accessible_name(widget_id, name)` / `Ui::set_accessible_description(widget_id, description)` update the shared spec and forward to the backend.
- `Ui::accessibility(widget_id) -> Option<&AccessibilitySpec>` exposes the metadata read-only.
- `WidgetSpec::with_accessible_name` / `with_accessible_description` builders mirror the other metadata builders.
- `Backend::set_accessible_name` / `set_accessible_description` have default implementations returning `GuiError::UnsupportedCapability("...")` — a backend without a native bridge must not silently ignore the request. No silent no-ops.
- Role overrides are deliberately not settable yet: every platform derives (or at least expects) the role from the native control class, so overriding it portably needs per-backend evidence first.

**Per-backend application (evidence required).**

- **GTK4 / AT-SPI (B-205):** apply name/description through `gtk::Accessible::update_property` (`accessible::Property::Label` / `Description`); roles come from the widget class. Evidence = an AT-SPI tree dump for a demo tree captured in the Linux lane.
- **Win32 / MSAA-UIA (B-206):** answer `WM_GETOBJECT` with an `IAccessible` returning NAME/DESCRIPTION/ROLE/STATE/DEFAULT_ACTION from the shared model; evidence = `AccessibleObjectFromWindow` output from a runtime smoke.
- **Cocoa / NSAccessibility (B-207):** apply `setAccessibilityLabel:` / `setAccessibilityHelp:` (and role strings) to the native views; evidence = live macOS smoke output, not a compile-only pass.
- **Mock:** stores the metadata in the created spec; tests assert both the `Ui` spec and the backend copy.

**Delivered (B-206, 2026-09-12):** Win32 serves `NAME`/`DESCRIPTION`/`ROLE`/`STATE`/`DEFAULT_ACTION` (plus location and hit-testing) from `WM_GETOBJECT` for the widget kinds whose window class belongs to the backend (`Window`, `Container`, `SplitPane`, `Canvas`, `DataGrid`): a minimal `IAccessible` object is built from an `NATIVE_GUI_A11Y` snapshot, and `Ui::set_accessible_name`/`set_accessible_description` update that snapshot live. Runtime evidence: `cargo test --features windows-backend --lib accessible`. Standard controls keep the system-provided accessible object; metadata overrides on them return the typed `UnsupportedCapability` error instead of a silent no-op, and replacing that object is tracked as B-221.**Delivered (B-221, 2026-09-12):** the standard controls (`Button`, `Label`, `Edit`, `ListBox`, `ComboBox`, `ProgressBar`, and the rest) are subclassed so `WM_GETOBJECT` serves the same shared snapshot — `Ui::set_accessible_name`/`Ui::set_accessible_description` now apply to every widget kind instead of returning the typed capability error. The served `IAccessible` answers name/description/role/state/default action from the shared model, delegates everything the model does not describe (child items, values, hit-testing, default actions) to the system standard object (`CreateStdAccessibleObject`), and resolves parent/sibling navigation and location through window handles so the replacement does not degrade the system object. Runtime evidence: `cargo test --features windows-backend --lib accessible` plus `standard_control_accessible_navigation_and_location`.**Implemented (B-207, 2026-09-12; live macOS smoke pending).** `crates/native-gui-cocoa/src/lib.rs` applies the shared metadata through the `NSAccessibility` selectors: `setAccessibilityLabel:` for the name and `setAccessibilityHelp:` for the description, both at creation (from `spec.accessibility`) and in the `Backend::set_accessible_name`/`set_accessible_description` overrides, plus `setAccessibilityRole:` for the kinds where AppKit derives no honest role (`Container` -> `AXGroup`, `Canvas` -> `AXImage`, `LinkLabel` -> `AXLink`); standard controls keep their class-derived role (the non-goal above), and `FileChooserDialog`/`AlertDialog` keep the derived button role because the native object is a trigger, not the dialog. The portable-role -> AppKit role table (`ns_role_string`) and the scoped-override rule (`role_override_for_kind`) are covered by macOS-gated unit tests, and the custom canvas view opts into `setAccessibilityElement:` so the applied label/role is actually exposed. The row stays open until the live macOS lane (B-181/B-200 pairing) captures AX evidence: `accessibilityLabel`/`accessibilityHelp`/`accessibilityRole` read back from named views after create and after a metadata update.
**Evidence rules.** A stored spec is not evidence. Each native cell must capture an accessibility-tree artifact (or equivalent query output) after widget creation and after a metadata update; the follow-up rows own their platform evidence and must keep the `UnsupportedCapability` error until the mapping is real.

**Non-goals.** Inferring semantics from Canvas paint commands (interactive drawings need an explicit semantics tree — B-129); overriding native roles where the platform derives them; a full compliance/audit claim.

### 8) Focus, tab order, and keyboard semantics (CAP-002)

**Scope.** Portable focusability, deterministic traversal, the focus-loss contract, and — in follow-ups — keyboard/char events, IME, accelerator precedence, and caret metrics. Split 2026-09-12 into B-223 (shared model + Mock, delivered), B-224 (native focus application + evidence), B-225 (keyboard/char + IME + accelerators + caret), and B-226 (keyboard/taborder examples + docs).

**Shared model (delivered by B-223, 2026-09-12).**

- `default_focusable(kind)` — every `WidgetKind` has an explicit default (interactive controls and `Canvas` focusable; layout/decoration kinds not). The match is exhaustive, so a new kind fails to compile until its default is chosen.
- `WidgetSpec.focusable: Option<bool>` plus `with_focusable`; `is_focusable(spec)` resolves override-then-default.
- Tab order is deterministic: candidates are the focusable widgets whose own and ancestors' `enabled` flags allow input, ordered by `WidgetId` (creation order). Visibility does not participate yet (the model has no per-widget hidden state).
- `Ui::{set_focusable, is_focusable, focus, focused, focus_order, focus_next, focus_previous}` — programmatic focus for any existing widget; traversal wraps at both ends and skips disabled subtrees; removing the focused widget clears the record.
- `UiEvent::FocusChanged { widget_id, focused }` — emitted by the backend on focus transitions (Mock today; native producers in B-224). `Ui` keeps its focus record in sync from the event.

**Backend contract.** `Backend::{set_focus, set_focusable}` default to the typed `GuiError::UnsupportedCapability` — no silent no-ops until the native mapping lands (B-224: GTK `grab_focus`/`set_can_focus`, Win32 `SetFocus`/`WS_TABSTOP` with `WM_SETFOCUS`/`WM_KILLFOCUS`, Cocoa `makeFirstResponder`).

**Native application (implemented by B-224, 2026-09-12; GTK/macOS smoke evidence pending).** Win32 `set_focusable` toggles `WS_TABSTOP`, `set_focus` calls `SetFocus` (hidden or disabled widgets return a typed error), and `WM_SETFOCUS`/`WM_KILLFOCUS` from `window_proc` and the standard-control subclass are bridged into `UiEvent::FocusChanged`; the runtime test `focus_moves_between_standard_controls_and_reports_events` is the Windows-lane artifact. GTK applies `set_can_focus`/`grab_focus` and reports `GtkEventControllerFocus` enter/leave (compile verified off-host; headless GTK smoke pending on the Linux lane). Cocoa checks `acceptsFirstResponder`, calls `makeFirstResponder:`, and reports the transition (cross-checked with `cargo check --target aarch64-apple-darwin --features cocoa-backend`; live macOS smoke pending). AppKit does not notify on user-driven first-responder changes, so those stay with the Cocoa event-bridge milestone (B-155).

**Evidence rules (B-224/B-225).** Focus is only portable when the same scenario passes on Mock and the native lanes with a focus artifact (focused-control query after `Ui::focus`, Tab/Shift+Tab traversal, focus-loss event on window deactivate). Mock fixtures are the oracle for ordering and skipping rules.

### 8.1) File-manager keyboard contract (FS-312, B-486)

**Scope.** The `gui_file_manager` shell wired only `Ctrl+T`/`Ctrl+W`; GH-032 wants the full shortcut set, a keyboard-complete dialog, and menu access keys. Two shared decisions came out of that wiring; both are API/contract surface, not example polish:

**Accelerator exception for text-editing strokes.** The CAP-002c contract says a registered menu accelerator claims its stroke before the widget sees it. That is wrong while a text control has focus: the control's own procedure already processed the key (Win32 `Ctrl+V` pastes text), so the app must not also run its global Paste command — a rename field would paste clipboard files behind the dialog. The rule (implemented in the Win32 pump as `is_text_editing_stroke`, and matched by GTK's widget-first key handling): while a `TextInput`/`TextArea` holds focus, the editing class — `Ctrl+C/X/V/Z/Y/A`, `Delete`, `Backspace` — never fires a registered accelerator; everything else (function keys, Alt combinations, plain keys from non-text widgets) keeps the documented precedence. Evidence: Win32 runtime tests `text_editing_strokes_stay_with_the_focused_text_control` and the existing `menu_accelerators_take_precedence_over_widget_keys` (which pins the non-text path).

**Access-key marker convention.** There was no portable way to spell a menu mnemonic: Win32 uses `&`, GTK `_`, and macOS has none. The settled convention: shared labels mark the mnemonic with `&` (`"&File"`, `"New &Folder"`, `&&` for a literal ampersand), and `menus::translate_access_keys(label, AccessKeyStyle::{Ampersand, Underscore, Plain})` does the per-lane translation — Win32 keeps the marker (`Alt` opens the menu), GTK rewrites `&X` to `_X` (underline), Cocoa strips it. The helper is total (no-marker labels pass through, trailing `&` stays literal) and unit-tested in `crates/native-gui-core/src/menus.rs`; GTK translates in `add_submenu`/`create_menu_item`, Cocoa in the same two places.

**Text selection API (from the rename prompt).** The rename prefill must select the basename so typing replaces the name and keeps the extension. That needs a shared setter: `WidgetSpec.text_selection: Option<(usize, usize)>` + `Ui::set_text_selection(widget_id, start, end)` (kind-guarded through `WidgetProperty::TextSelection` on `TextInput`/`TextArea`, `start > end` rejected). Offsets count characters (Unicode scalars), not bytes or UTF-16 units, so `(0, stem)` means the same thing on every lane; Win32 converts to UTF-16 units for `EM_SETSEL` (`utf16_units_for_chars` helper), GTK applies `select_region`/`TextBuffer::select_range` directly, Mock records the range on its spec. `Backend::set_text_selection` is defaulted to the typed `UnsupportedWidget("set_text_selection")`, so the Cocoa lane fails loudly instead of silently dropping the range until its mapping lands (follow-up row). `gui_file_manager` uses it for the rename prefill (`file_manager_ops::basename_selection`) and the dialog focuses its input on show so Enter submits (`TextSubmitted`) and Escape cancels from anywhere.

**Dialog keyboard rules (example-level, reusable).** The shared prompt/confirm dialog focuses its input on show instead of the OK button: a plain button has no Enter-to-default behavior on every lane, and the focused input routes Enter to `TextSubmitted` uniformly. Escape is handled by the shell from any focused widget while the dialog reports itself visible (`DialogWidgets::is_visible`), and the shell ignores Enter on the file grid unless the grid has focus. Arrow-key selection stays native on every lane (list-box selection events).

### 9) Theming and art provider (CAP-004)

**Scope.** Theme tokens (colors, spacing, typography), per-widget overrides, system light/dark detection with change events, and stock art/icon lookup with DPI variants. Split 2026-09-12 into B-229 (shared model + Mock, delivered), B-230 (native application + screenshot evidence), B-231 (system detection + `ThemeChanged` + capability reporting), and B-232 (art/icon provider + artprov example + docs).

**Shared model (delivered by B-229, 2026-09-12).**

- `ThemeMode::{Light, Dark}` with stable `as_str` identifiers and built-in `Theme::{light, dark}` token sets: colors (background, surface, text, text_muted, accent, border, warning, error), spacing (xs/sm/md/lg/xl logical pixels), typography (body/label/title/heading points). Spacing and typography scales are shared across modes; colors differ.
- `Ui::{set_theme, set_theme_mode, theme, theme_mode}` — the resolved theme is recorded on the `Ui` even when the backend cannot apply it yet; the backend error is still returned so a missing native mapping is never silent.
- Per-widget overrides: `ThemeOverride::{Background, Foreground, Padding, FontSize}` stored through `Ui::{set_theme_override, theme_overrides, clear_theme_overrides}` with widget validation (no `WidgetSpec` field needed, so widget construction stays untouched).
- `Backend::{set_theme, set_theme_override, clear_theme_overrides}` default to the typed `GuiError::UnsupportedCapability` — no silent no-ops until the native mapping lands.

**Native application (B-230) and evidence.** GTK maps tokens through a CSS provider; Win32 maps colors to brushes (`WM_CTLCOLOR*` paths and custom classes) and typography to fonts; Cocoa maps to appearance/`NSColor`/`NSFont`. Acceptance is per-lane screenshot evidence that native control rendering does not regress and that token application is observable (background/text color change in a capture), not merely stored. Implemented 2026-09-12 (B-230): Win32 runtime test `theme_applies_colors_fonts_and_survives_mode_switch` plus captures of `gui_widget_theme` (dark tokens visible) and re-captured representative examples; GTK and Cocoa carry the implementation with the Linux/macOS capture lanes outstanding (compile-verified via the Cocoa cross-check; GTK is CI-only).

**Detection and events (B-231).** `Backend::system_theme_mode` plus `UiEvent::ThemeChanged` for light/dark transitions with capability flags; Mock fixtures inject modes deterministically (no OS reads in tests). Implemented 2026-09-13: `ThemeCapabilities { system_detection, change_events }` with honest `none()`/`None` trait defaults, `Backend::{theme_capabilities, system_theme_mode}`, `UiEvent::ThemeChanged { mode }` (informational; de-duplicated per backend), Win32 `AppsUseLightTheme` registry detection plus `WM_SETTINGCHANGE` handling (runtime-tested), GTK `gtk-theme-name`/`gtk-application-prefer-dark-theme` notifications, and Cocoa `effectiveAppearance` plus an `AppleInterfaceThemeChangedNotification` observer. GTK/macOS runtime evidence shares the outstanding B-230 capture lanes.

**Stock art provider (B-232).** `crates/native-gui-core/src/artprov.rs` owns the portable tier: a bounded `IconRole` set (26 roles, each with a stable identifier, a freedesktop `xdg_name()`, and a deterministic glyph built from analytic shapes with 4x4 supersampling), `IconSize::{Small, Large}` DPI variants (16/32 logical px), and `render_stock_icon(role, size, mode, scale)` resolving the glyph palette from the active `Theme` — so theme-aware resolution is a property of the pixels, not a naming convention. `Ui::{stock_icon, stock_icon_at_scale}` serve the portable tier on every lane; `StockIcon::to_bmp` composites straight alpha over a caller-provided background so `Image` widgets can display the provider's own rasters until typed image resources accept pixels. The optional native tier (`Backend::native_stock_icon` + `Backend::art_capabilities`) is where lanes genuinely differ and is typed-error-first: Win32 resolves the shell stock-icon table through `SHGetStockIconInfo` plus the legacy `IDI_QUESTION` resource (extended by B-581; runtime test `native_stock_icons_resolve_system_art_and_reject_unmapped_roles`), GTK resolves the role's `xdg_name()` in the icon theme with a `-symbolic` fallback and rejects GTK's `image-missing` fallback (runtime test `native_stock_icons_resolve_through_the_icon_theme`, 52/52 probes on Adwaita 46), and Cocoa resolves SF Symbols on macOS 11+ with `NSImageName*` fallbacks (runtime test `native_stock_images_resolve_appkit_art`, executed by the public `cocoa-macos` CI cell); every unmapped role returns `GuiError::UnsupportedCapability` instead of fabricated art, and capability flags (`native_icons`/`dpi_variants`/`theme_aware`) stay honest per lane. Evidence: the `gui_artprov`/`mock_artprov` pair (21 Mock scenarios covering role/size/mode coverage, determinism, the BMP bridge, idle-render no-ops, and the capability-error contract) plus a refreshed Win32 capture; the demo's Linux capture cell awaits the GTK positioned-layout fix (B-584), and the live macOS capture stays on the macOS capture lane.

**Native-tier expansion and role batch 2 (ARTPROV-UI-002, B-581; doc-first 2026-09-25).** The portable tier covers every role on every lane; the native tier should cover every role a platform genuinely ships art for, because apps want OS art (folders, trash, search, settings) wherever it exists — and the set lacked the two most common navigation verbs, which app toolbars were faking with text arrows.

- **Win32 — shell stock icons.** `win32_stock_icon_id` becomes a two-path mapping. Roles with a modern shell rendition resolve through `SHGetStockIconInfo` (`SHGSI_ICON` plus `SHGSI_SMALLICON`/`SHGSI_LARGEICON` for the two `IconSize` variants): Application (`SIID_APPLICATION`), Error (`SIID_ERROR`), Warning (`SIID_WARNING`), Information (`SIID_INFO`), Folder (`SIID_FOLDER`), File (`SIID_DOCNOASSOC`), Delete (`SIID_DELETE`), Search (`SIID_FIND`), Help (`SIID_HELP`), Preferences (`SIID_SETTINGS`). `Question` keeps the legacy `LoadImageW` path because the shell has no question stock icon. Both paths converge on the existing `HICON` → straight-alpha RGBA conversion, so the raster contract and `StockIcon.source = Native` are unchanged. Roles the shell cannot express (document/action verbs such as New/Open/Undo, and the batch-2 navigation roles) keep the typed `UnsupportedCapability` — refusal stays a feature, not a fallback to fabricated art.
- **Cocoa — SF Symbols with named-asset fallback.** The `NSImageName*` table stays as the fallback for pre-11 systems (`NSApplicationIcon`, `NSFolder`, `NSInfo`, `NSCaution`); a new symbol table resolves every role through SF Symbols (`imageWithSystemSymbolName:accessibilityDescription:`, macOS 11+), guarded by `respondsToSelector:` at runtime. Resolution order per request: symbol (if the selector exists and returns an image), then named asset, then the typed capability error — so one binary serves old and new systems honestly. Representative symbols: `doc.badge.plus` (new), `folder` (open/folder), `square.and.arrow.down` (save), `xmark` (close), `trash` (delete), `doc.on.doc` (copy), `doc.on.clipboard` (paste), `arrow.uturn.backward`/`arrow.uturn.forward` (undo/redo), `arrow.clockwise` (refresh), `magnifyingglass` (search), `gearshape` (preferences), `house` (home), `doc` (file), `info.circle` (information), `exclamationmark.triangle` (warning), `xmark.octagon` (error), `questionmark.circle` (question/help), `play.fill`/`stop.fill` (play/stop), `arrow.up` (navigate up), `chevron.backward`/`chevron.forward` (batch 2), `app` (application).
- **GTK — unchanged lookup, new evidence.** The icon-theme lookup by `xdg_name` already spans the role set; the row records runtime evidence instead of a compile-only claim: a headless Xvfb test resolves `IconRole::ALL` and asserts non-empty rasters for the standard icon themes.
- **Role batch 2.** `IconRole::{NavigateBack, NavigateForward}` with the stable ids `navigate-back`/`navigate-forward`, freedesktop names `go-previous`/`go-next`, mirrored portable glyphs, and the native mappings above (GTK theme lookup; Cocoa `chevron.backward`/`chevron.forward`; Win32 typed refusal).
- **Evidence rules.** Win32 extends `native_stock_icons_resolve_system_art_and_reject_unmapped_roles` to the shell-icon roles plus at least one honest refusal per class; GTK adds the headless all-roles test; Cocoa stays cross-target compile verification with the live smoke on the macOS lane. Re-capture the `gui_artprov` cell when the demo's probe sets change.

**Icon-bearing buttons (ARTPROV-UI-005, B-586; doc-first 2026-09-25).** Toolbars demonstrate the provider (B-483/B-582), but ordinary `Button` and `FileChooserDialog` widgets could only render text, so app file actions (`gui_notepad`'s Open/Save row) carried no native art. This lands the button half of ARTPROV-UI-004 (B-583); menu-item art is designed below under B-583.

- **Shared model.** `WidgetSpec::icon: Option<IconRole>` sits behind the `WidgetProperty::ButtonIcon` applicability row (`Button` + `FileChooserDialog`), set through `Ui::set_icon(widget_id, Option<IconRole>)`; the defaulted `Backend::set_icon` refuses with the shared typed error (`UnsupportedWidget("set_icon")`), and `None` clears the icon. The icon always renders *beside* the label — there is no icon-only button mode in this row, so the accessible name stays the visible text.
- **Native mappings.** GTK composes the button child as a horizontal box (art-provider image from the role rendered at the small edge, plus the label) and recomposes it on `set_icon`/`set_text`. Win32 attaches a one-image `ILC_COLOR32` list (the B-483 raster path) through `Button_SetImageList` (`BCM_SETIMAGELIST`, DPI-scaled small-icon edge) — the v6 API that keeps the caption; the `BM_SETIMAGE` route was measured to need `BS_ICON`, which hides the label — with the list tracked per widget, destroyed on replace/remove, and a typed `UnsupportedCapability("button_icons")` refusal where the control cannot draw an image list. Cocoa resolves SF Symbols with the pre-11 named-asset fallback (`cocoa_stock_image`) onto `NSButton.setImage:`.
- **Mock.** The spec records the role; the guard-matrix oracles cover wrong-kind rejection and the round-trip.
- **Evidence rules.** A Win32 runtime test asserts a live button reports the attached image list through `BCM_GETIMAGELIST` (it runs under a thread-local ComCtl32 v6 activation context, since `Button_SetImageList` is v6-only and libtest binaries embed no manifest) and that replace/clear detach it; the GTK lane asserts the child composition; Cocoa is cross-target compile verification with the live smoke on the macOS lane.
- **Example adoption.** `gui_notepad`'s file row (Open, Save; Save As stays text-only because no shipped role describes it), then the focused app set the user request named (paint, calendar planner, preferences, photo gallery, access). Icons render with the theme that was active when set, matching the B-483 toolbar contract.

**Icon-bearing menu items (ARTPROV-UI-004, B-583; doc-first 2026-09-28).** Toolbars (B-483/B-582) and ordinary buttons (B-586) demonstrate the art provider, but application menu items (window menu bars and widget context menus) could only render plain text labels and optional shortcut hints. Standard desktop user interfaces historically pair common menu commands (New, Open, Save, Close, Delete, Undo, Redo, Cut, Copy, Paste, Preferences, Help) with recognizable glyphs in the menu gutter to accelerate visual scanning without displacing accelerator cues or access-key mnemonics. This section establishes the doc-first contract for menu-item icon art across Mock, Win32, GTK4, and Cocoa.

- **Shared model.** Unlike buttons, menu items are identified by `MenuItemId` rather than `WidgetId` and are managed through `Ui` menu methods. The shared tier extends menu item authoring with additive icon-aware APIs:
  - Additive creation methods: `Ui::add_menu_item_with_icon(menu_id: MenuId, text: &str, shortcut: Option<&str>, icon: Option<IconRole>) -> GuiResult<MenuItemId>` and `Ui::insert_menu_item_with_icon(menu_id: MenuId, index: usize, text: &str, shortcut: Option<&str>, icon: Option<IconRole>) -> GuiResult<MenuItemId>` (`None` keeps the item text-only, preserving existing `add_menu_item`/`add_menu_item_with_shortcut` behavior).
  - Additive mutation and query: `Ui::set_menu_item_icon(item_id: MenuItemId, icon: Option<IconRole>) -> GuiResult<()>` (updates or clears the icon in place) and `Ui::menu_item_icon(item_id: MenuItemId) -> Option<IconRole>`.
  - State bookkeeping: `Ui` tracks `menu_item_icons: HashMap<MenuItemId, IconRole>` (or structured `MenuItemSpec` records); `None` clears the mapping. Removing an item via `remove_menu_item` or detaching an entire submenu tree via `remove_submenu` purges associated icon records so stale identifiers never leak.
  - Backend contract: `Backend` gains `set_menu_item_icon(&mut self, item_id: MenuItemId, icon: Option<IconRole>) -> GuiResult<()>` defaulted to `Err(GuiError::UnsupportedCapability("menu_item_icons".to_owned()))`. Backend implementations of `create_menu_item` and `insert_menu_item` or an icon-aware creation hook consume the initial icon so creation does not require a second round-trip. Unmapped backends report the typed capability error rather than silently ignoring the icon.
- **Native mappings.**
  - **Win32 — `MIIM_BITMAP` with 32bpp premultiplied ARGB DIBs.** Win32 menu items attach bitmaps through `SetMenuItemInfoW` (`MENUITEMINFOW` with `fMask = MIIM_BITMAP` and `hbmpItem = HBITMAP`). Icons are rasterized from `IconRole` using the small DPI-scaled system menu icon metric (`GetSystemMetrics(SM_CXSMICON)` / `GetSystemMetrics(SM_CYSMICON)`, 16x16 at 96 DPI, scaled by monitor DPI). The raster is generated via the established B-483/B-586 premultiplied 32bpp DIBSection path (`CreateDIBSection` with `BI_RGB`, 32bpp, negative height for top-down scanlines, straight alpha premultiplied by RGB). The created `HBITMAP` is tracked per `MenuItemId` in `Win32Backend` and freed via `DeleteObject` when the icon is replaced or removed, or when the menu is destroyed. Passing `None` to `set_menu_item_icon` sets `hbmpItem = NULL` and deletes the previous bitmap handle. Mnemonics (`&`) and tab-separated accelerator strings (`\tCtrl+O`) remain in the text label; the bitmap renders cleanly in the dedicated menu gutter to the left of the label, separate from checkmarks (`MIIM_CHECKMARKS`).
  - **GTK4 — `gio::MenuItem::set_icon` and popover composition.** GTK4 menu bars and context popovers derive from `gio::Menu` models (`gtk::PopoverMenuBar`, `gtk::PopoverMenu`). `gio::MenuItem::set_icon` takes a `gio::Icon`: roles with standard freedesktop names map to `gio::ThemedIcon::new(role.xdg_name())`; for portable rasters or roles without theme icons, a `gdk::Texture` is created from the rendered RGBA buffer via `gdk::MemoryTexture::new`. Passing `None` clears the icon via `gio::MenuItem::set_icon(&item, Option::<&gio::Icon>::None)`. In Adwaita and GNOME HIG styling, the icon appears leading the label, with mnemonic underlines (`_`) and right-aligned keyboard accelerators preserved.
  - **Cocoa — `NSMenuItem.setImage:`.** `NSMenuItem` natively provides the `image` property (`-[NSMenuItem setImage:]`). AppKit resolves the icon through SF Symbols on macOS 11+ (`[NSImage imageWithSystemSymbolName:accessibilityDescription:]`) with the pre-11 named-asset fallback (`cocoa_image_name`), reusing the established `cocoa_stock_image` helper. Sized to the standard AppKit menu icon dimension (16.0 x 16.0 logical points via `[image setSize:NSMakeSize(16.0, 16.0)]`). Passing `None` clears the image via `[item setImage:nil]`. Keyboard equivalents (`keyEquivalent` and `keyEquivalentModifierMask`) and state marks remain in their standard AppKit positions.
- **Mock.** The `MockBackend` records `menu_item_icons: HashMap<MenuItemId, IconRole>` (or extends its internal menu item records); the Mock oracle tests creation with icon, updating with `set_menu_item_icon`, clearing with `None`, and proper bookkeeping cleanup upon `remove_menu_item` and `remove_submenu`.
- **Accessibility and keyboard interaction.**
  - Decorative icons: The menu icon serves as a visual reinforcer; the accessible name remains the item's label (with mnemonics translated or stripped per `translate_access_keys`). Screen readers announce the label and shortcut without announcing raw icon resource names or paths.
  - Keyboard accelerators and mnemonics: Mnemonics (`Alt` + access key on Windows, `_` on GTK) and accelerators (`Ctrl+O`, `Ctrl+S`) function identically whether an icon is present or not.
  - Checkable items: For checkable menu items, the icon resides in the icon gutter, distinctly separate from the checkmark state indicator across all platforms.
- **Evidence rules.**
  - Win32: A runtime test asserts that an icon-bearing menu item returns a non-null `hbmpItem` via `GetMenuItemInfoW(..., MIIM_BITMAP, ...)`, that replacing the icon frees the previous `HBITMAP` and assigns the new one, and that clearing with `None` resets `hbmpItem` to NULL.
  - GTK: Test asserts that `gio::MenuItem` carries the expected icon attribute and does not regress accelerator propagation.
  - Cocoa: Cross-target compile verification against `aarch64-apple-darwin` with runtime smoke verification on the macOS lane.
- **Example adoption.**
  - `gui_wysiwyg_editor`: File (Open, Save, Close) and Edit (Undo, Redo, Cut, Copy, Paste, Delete) menus gain matching art-provider roles.
  - `gui_notepad`: File menu gains Open and Save icons matching the button row.
  - `gui_file_manager`: File and View menus gain navigation and action icons.

**Non-goals.** A CSS-like styling language; per-state (hover/pressed) theming beyond what native backends expose; pixel-identical cross-platform rendering.

**Keyboard, char, IME, and accelerator contract (delivered by B-225, 2026-09-12; standard-control IME commits added by B-228, 2026-09-13; GTK/macOS evidence pending).**

- **Events.** `UiEvent::KeyDown`/`KeyUp` carry the raw stroke (backend key name plus ctrl/shift/alt) for every widget the backend owns, generalizing the Canvas-only B-058 path. `UiEvent::Char` carries committed text — direct typing and IME results alike, one event per commit, possibly several scalars — and `UiEvent::CompositionChanged` carries the IME preedit (`Some(preedit)` while composing, one `None` when the composition ends).
- **Ordering.** A text-producing stroke reports `KeyDown`, then its `Char`, then `KeyUp`; the commit is never interleaved with an active composition. An IME commit may arrive without a preceding `KeyDown` (candidate picked with the pointer), and the relative order of the commit `Char` and the ending `CompositionChanged(None)` is platform-defined (Win32 commits before the end marker; GTK clears the preedit first), so apps treat them as independent signals. Control characters (`Tab`, `Enter`, accelerator control codes) are keys, not text, and never surface as `Char`.
- **Accelerators.** A registered menu accelerator claims its stroke: the backend reports `MenuItemSelected` and no `KeyDown`/`Char` for it (the would-be character is dropped), while the `KeyUp` still arrives so apps can clear pressed-key state. Unclaimed strokes reach the focused widget. Win32 resolves this in the pump from its `menu_shortcuts` table; GTK registers application accelerators and Cocoa menu key equivalents are claimed by AppKit before `keyDown:`. The GTK precedence order relative to the widget key controller still needs the Linux smoke confirmation.
- **Backends.** Win32 bridges `WM_KEYDOWN`/`WM_KEYUP`/`WM_SYSKEYDOWN`/`WM_SYSKEYUP`, `WM_CHAR` (surrogate pairs joined into one `Char`), and `WM_IME_STARTCOMPOSITION`/`WM_IME_COMPOSITION` preedits/`WM_IME_ENDCOMPOSITION` (read at pump time through `ImmGetCompositionStringW`) from `window_proc` and the standard-control subclass; the runtime tests `keyboard_text_input_follows_the_ordering_contract`, `menu_accelerators_take_precedence_over_widget_keys`, and `ime_composition_lifecycle_reports_preedit_and_end` are the Windows artifact. GTK attaches an `EventControllerKey` to focusable widgets (guarded by focus state so bubbled child events are not re-reported) and bridges the canvas `IMMulticontext` commit/preedit signals. Cocoa reports `keyDown:`/`keyUp:` and the committed characters from the canvas view; IME on Cocoa needs the `NSTextInputClient` bridge (B-155). Standard text controls now report commits through `Char` as well (B-228): Win32 snapshots the IME result string (`GCS_RESULTSTR`) in the standard-control subclass — where `Edit`/`TextArea` handle compositions internally and never emit `WM_CHAR` for them, while direct typing keeps its single `WM_CHAR` path — and GTK observes the widget's own `IMMulticontext` (located through the internal `EventControllerKey` that `GtkText`/`GtkTextView` register, so no second context is installed) for commits and preedits alike; `TextChanged` remains the value-level signal. B-228 runtime artifacts on Win32: `ime_commit_result_reports_char_before_composition_end` and `ime_commit_bridge_keeps_direct_typing_to_one_char`; the GTK commit smoke is an outstanding CI step.
- **Mock.** `crates/native-gui/tests/functional_flow.rs::functional_keyboard_text_and_ime_events_preserve_contract` is the Mock oracle for the event stream (the IME commit sample uses "日本").
- **Caret contract (documentation only).** The keyboard events are the input half of a custom editor; caret geometry is owned by the text/Canvas work: `Canvas` text layout (B-126) and `StyledText` (B-079) provide the caret position and metrics (line height, advance) through their text APIs, and the editor maps them itself — this contract adds no caret engine and no caret events. Until B-126/B-079 land, apps placing a caret in `Canvas` content position it with their own metrics from the `Char`/`CompositionChanged` preedit they receive.
- **Evidence rules (B-225).** Runtime ordering, precedence, and composition artifacts are required per lane; a compile-only pass is not parity. Win32 has runtime tests; GTK and macOS carry the implementation only, with headless GTK and live macOS smokes as the outstanding CI steps.

### 10) Photo gallery library designs (PG-100)

**Scope.** The three portable library gaps the photo-gallery epic needs before its tile grid and viewer can be built (`docs/prds/prd-photo-gallery.md` section 8): clickable/activatable `Image` (PG-101 / B-235), `ImageFit` (PG-102 / B-236), and `FileChooserDialog` folder-pick mode (PG-103 / B-237). Documentation only — no code in this row. Every proposed signature was checked against `crates/native-gui-core/src/widgets.rs`, `crates/native-gui-core/src/ui.rs`, `crates/native-gui-core/src/events.rs`, `crates/native-gui-core/src/focus.rs`, and the Mock/GTK/Win32/Cocoa backends on 2026-09-13; where the source already ships the shape, the entry says *exists*.

**Today, in one paragraph.** `WidgetKind::Image` is a static display control on every lane. GTK creates a `gtk::Picture` (from `spec.image_source` when present) with no controllers; Win32 creates an owner-drawn `STATIC` (`SS_OWNERDRAW`, no `SS_NOTIFY`) decoded through GDI+ and painted by `paint_image_asset` (contain-fit, centered, white letterbox); Cocoa creates an `NSImageView` loaded by `apply_image_source` (a missing file leaves the view empty). None of the three emits `Clicked` or `Activated`, none honors a fit policy explicitly, and `Image` is deliberately non-focusable (`default_focusable` in `crates/native-gui-core/src/focus.rs`), so a composed thumbnail grid has no per-tile interaction. `FileChooserDialog` is an open-file-only button on all three lanes: GTK passes `FileChooserAction::Open` and hard-codes "Select File"/"Open"; Win32's `BN_CLICKED` path calls `choose_file_with_dialog` (open dialog); Cocoa's `ACTION_KIND_FILE_CHOOSER` target runs `run_open_panel()`, which sets `setCanChooseFiles: YES` and `setCanChooseDirectories: NO`.

#### 10.1 Clickable and activatable `Image` (PG-101, B-235)

**Events — no new variants required.** The shared vocabulary already exists and is used by other kinds: `UiEvent::Clicked { widget_id }` and `UiEvent::Activated { widget_id, index: Option<usize> }`. The PRD sketch wrote `index: 0`; the real type is `Option<usize>`, and `Image` reports `index: None` because it has no rows. Single click emits `Clicked`; double click emits `Activated`; when the image is focused, `Enter`/`Space` emits `Activated` (the keyboard activation path other controls get from their native controls). This keeps the API additive and the event names consistent with `ListView`/`DataList`/`TreeView`.

**Focusability — opt-in, default unchanged.** `default_focusable(WidgetKind::Image)` stays `false`: decorative images must not join the tab order, and flipping the default would silently change every existing example's traversal. A gallery grid opts in per tile with the existing `Ui::set_focusable(widget_id, true)` (CAP-002, B-223/B-224: `WidgetSpec.focusable` override, Mock traversal, Win32 `WS_TABSTOP`, GTK `set_can_focus`, Cocoa first-responder request). `Activated`s keyboard path is therefore only promised for images whose app opted in; an image that was never made focusable still receives pointer events.

**Per-backend mapping.**

- **GTK.** Attach a `gtk::GestureClick` to the `Picture` at creation: `n_press == 1` behavior is delivered by `pressed`/`released` on button 1 (emit `Clicked` once per single click, not twice for a double), and `n_press == 2` emits `Activated`. Keyboard: attach an `EventControllerKey` guarded by `is_focus()` and map `Return`/`KP_Enter`/`space` to `Activated`, mirroring the Canvas key path from B-058/B-225. `set_focusable` already routes to `set_can_focus` for any widget, so no new focus plumbing is needed.
- **Win32.** Add `SS_NOTIFY` to the existing `SS_OWNERDRAW` style. The `WM_COMMAND` bridge already maps `STN_CLICKED` for `LinkLabel`; extend it with `WidgetKind::Image`: `STN_CLICKED` → `Clicked`, `STN_DBLCLK` → `Activated`. Keyboard: with `WS_TABSTOP` set by `set_focusable`, extend the standard-control subclass chain (`control_subclass_proc`, B-221) with an image arm that maps `WM_KEYDOWN` `VK_RETURN`/`VK_SPACE` to a bridged `Activated` (same `WM_BRIDGED_*` pump pattern as the other controls). Painting is untouched: `WM_DRAWITEM` keeps flowing through `paint_image_asset`.
- **Cocoa.** Attach an `NSClickGestureRecognizer` to the `NSImageView` through a runtime-declared gesture target (the `NativeGuiActionTarget` pattern): `numberOfClicksRequired = 1` → `Clicked`, a second recognizer with `2` → `Activated`. Keyboard needs a runtime-declared `NativeGuiImageView` subclass with `acceptsFirstResponder` (only when focusable) and `keyDown:` mapping Return/space to `Activated`, plus an `Image` entry in `is_control` so `set_focusable` reaches `setRefusesFirstResponder`. Until that lands, Cocoa is honestly typed: `set_focusable` rejects `Image` (`UnsupportedWidget`) and `set_focus` fails the plain image view's `acceptsFirstResponder` check with a typed `GuiError::Backend`. Cross-target compile verification only; the live macOS smoke stays with the PG-112 evidence lane.

**Mock semantics.** No backend work is needed for the metadata path: Mock stores the spec and the dispatch pipeline already delivers `Clicked`/`Activated` (B-031). The Mock oracle is a functional test that (1) pushes both events for an image and asserts handler delivery, (2) asserts `Ui::activate(image)` behaves like a click, and (3) asserts the opt-in traversal rule — a default `Image` is absent from `Ui::focus_order()`, and becomes part of it (between its creation-order neighbors) after `set_focusable(true)`.

**Unsupported-capability rules.** Wrong kinds keep returning `GuiError::UnsupportedWidget("set_image_*")` (the existing `set_image_source` guard is the template). A lane that cannot deliver a documented behavior returns `GuiError::UnsupportedCapability` with a stable identifier — for example `"image_activate_keyboard"` on a backend whose native view cannot take focus — never a silent no-op and never a fabricated event. `Ui::activate` on an image extends the existing `Backend::activate` contract: Mock already pushes `Clicked`; PG-101 must add an `Image` arm on the native lanes — GTK and Cocoa currently reject it with `UnsupportedWidget("activate")` (Cocoa's allowlist and GTK's match arm both exclude `Image`), and Win32 sends `BM_CLICK`, which owner-drawn statics ignore, so the new arm queues `Clicked` the way the existing `LinkLabel` arm queues `LinkActivated`.

**Test plan.** Shared: widget-builder and setter tests in `crates/native-gui-core/src/ui.rs` (spec round-trip; wrong-kind guards). Functional: `crates/native-gui/tests/functional_flow.rs` — click/activate delivery plus the focus opt-in rule. Win32: runtime tests that inject `WM_COMMAND`/`STN_CLICKED`/`STN_DBLCLK` and a bridged key message and assert the exact event sequence; a `GetWindowLongW` style check for `SS_NOTIFY`/`WS_TABSTOP`. GTK: CI-lane check plus a headless smoke note (Xvfb capture of a composed grid is PG-112's evidence, not this row's). Cocoa: cross `cargo check --target aarch64-apple-darwin --features cocoa-backend` and a compile-time unit test for any pure mapping; live smoke listed as outstanding. Docs: `docs/reference/widget-reference.md` Image section + this design.

**Delivered (B-235, 2026-09-13).** `Image` now reports `Clicked` on a single click and `Activated { index: None }` on a double click on every lane: Mock (functional oracle `functional_image_click_activate_and_focus_opt_in`), Win32 (`SS_NOTIFY` on the owner-drawn static with `STN_CLICKED`/`STN_DBLCLK` arms in the command bridge, an `Image` arm in `Ui::activate` that queues `Clicked`, and Return/Space reporting `Activated` through the standard-control key bridge — runtime test `image_click_activate_and_keyboard_events`), GTK (`GestureClick` press/release counts plus a focus-guarded `EventControllerKey`), and Cocoa (`NSClickGestureRecognizer` pair on the retained action target, `NativeGuiImageView` first-responder/`keyDown:` path, `Image` added to `is_control` and the `activate` allowlist). Default focusability stays `false`, so decorative images keep their tab order; a gallery grid opts tiles in per tile with `set_focusable`. GTK/Cocoa carry compile/cross-target verification on this host, with their runtime smokes on the Linux/macOS lanes.

#### 10.2 `ImageFit` (PG-102, B-236)

**Shared model.** `pub enum ImageFit { Contain, Cover, Fill, None }` (public, `Copy`, with stable `as_str` identifiers for diagnostics), `WidgetSpec.image_fit: ImageFit` + `with_image_fit`, `Ui::set_image_fit(widget_id, fit)` (kind guard: `WidgetKind::Image` only, `UnsupportedWidget("set_image_fit")` otherwise) and `Backend::set_image_fit` storing/forwarding per lane. The default is `Contain`, which preserves today's Win32 math and GTK's `Picture` default; no existing example changes behavior.

**Semantics (frozen).**

- `Contain` — uniform scale so both axes fit inside the widget; letterbox on the shorter axis; centered.
- `Cover` — uniform scale so both axes fill the widget; the longer axis overflows and is cropped; centered.
- `Fill` — non-uniform scale to both axes (stretches; no crop, no letterbox).
- `None` — natural size, one image pixel per device-independent pixel at 96 DPI (hi-DPI variants stay with typed image resources, B-125), centered and clipped to the widget; no scaling up or down.

All four share centered alignment so a widget's `set_position`/`set_size` tells the whole story. RTL mirroring and alignment overrides are out of scope for this cut.

**Per-backend mapping.**

- **Win32.** Extend the `paint_image_asset` math (currently contain): `Contain` = current min-scale path; `Cover` = max-scale path plus a source-rectangle `StretchBlt` crop; `Fill` = `StretchBlt` to the full client rect; `None` = natural-size `StretchBlt` centered (the static's DC clips the overflow). Decode caching and the replace/`remove` lifetime rules are unchanged.
- **GTK.** `Contain`/`Cover`/`Fill` map directly to `gtk::Picture::set_content_fit(gtk::ContentFit::{Contain, Cover, Fill})`. `ContentFit` has no "natural size" value, so `None` returns `GuiError::UnsupportedCapability("image_fit_none")` in the first cut; the candidate upgrade (`ContentFit::ScaleDown` + `set_can_shrink(false)`) must be verified on the Linux lane before it is claimed, and the typed error keeps the gap honest until then.
- **Cocoa.** `Contain` → `NSImageScaleProportionallyUpOrDown`, `Fill` → `NSImageScaleAxesIndependently`, `None` → `NSImageScaleNone` (all centered). `NSImageScaling` cannot express `Cover`; the chosen path is the `NativeGuiImageView` draw override (compute `max` scale, `drawInRect:fromRect:operation:fraction:` with a clip to bounds) landed with the macOS smoke. Until that is verified, Cocoa returns `UnsupportedCapability("image_fit_cover")` so a tile that asked to cover never silently letterboxes.

**Mock semantics.** The spec field is the state: `set_image_fit` updates it (and the `Ui` copy) and forwards to the backend; tests assert round-trip, the default, and that the setter is rejected for non-image kinds. Mock has no pixels, so fit math is oracle-tested on the lanes that paint (Win32 pixel probes; GTK/Cocoa visual smoke).

**Unsupported-capability rules.** Stable identifiers `"image_fit_none"` (GTK first cut) and `"image_fit_cover"` (Cocoa first cut); every typed error is asserted in a test so the gap cannot regress into a silent fallback. Calling the setter on a backend that has no image surface at all (for example a future backend without `Image`) must surface a typed error, not store-and-ignore.

**Test plan.** Shared: builder/default/setter unit tests. Win32: extend the image runtime test with a pixel-level probe per fit (a known 2×1 bitmap stretched into a 4×2 control distinguishes Contain/Fill; a 1×1 center probe distinguishes Cover/None), plus a re-set test proving `InvalidateRect` repaints with the new fit. GTK/Cocoa: cross-check compile plus the lane smokes listed above. Docs: `docs/reference/widget-reference.md` Image section.

**Delivered (B-236, 2026-09-13).** `ImageFit { Contain (default), Cover, Fill, None }` is public with stable `as_str` identifiers; `WidgetSpec.image_fit`/`with_image_fit` and `Ui::set_image_fit` validate the `Image` kind and record the mode. Mock stores it (unit `set_image_fit_round_trips_and_rejects_non_image` plus the functional image test); GTK maps Contain/Cover/Fill to `gtk::ContentFit` and returns `UnsupportedCapability("image_fit_none")` for `None`; Win32 persists the mode in an `NATIVE_GUI_IMAGE_FIT` window property and paints through the pure `image_fit_geometry` helper (Cover center-crops, None stays natural), with `image_fit_geometry_covers_all_modes` plus a runtime `set_image_fit` prop assertion in `image_click_activate_and_keyboard_events`; Cocoa maps Contain/Fill/None to `NSImageScaling` and returns `UnsupportedCapability("image_fit_cover")` until the `NativeGuiImageView` draw path is verified. The Win32 pixel-level probe was superseded by the pure geometry oracle; captures ride PG-112.

#### 10.3 `FileChooserDialog` folder-pick mode (PG-103, B-237)

**Shared model.** `pub enum FileChooserMode { OpenFile, PickFolder }` (public, `Copy`, `Default = OpenFile` with `as_str` identifiers), `WidgetSpec.file_chooser_mode: FileChooserMode` + `with_file_chooser_mode`, `Ui::set_file_chooser_mode(widget_id, mode)` with a `WidgetKind::FileChooserDialog` kind guard (`UnsupportedWidget("set_file_chooser_mode")`), and `Backend::set_file_chooser_mode`. The mode applies to the next time the dialog is invoked; it does not retroactively change an open dialog, and the row does not add dialog filters, multi-select, or save mode.

**Result shape.** Unchanged: the chosen path (file or folder) arrives as `UiEvent::SelectionChanged { widget_id, selected: Some(path), index: None }`; cancel arrives with `selected: None`. The existing GTK/Win32/Cocoa producers keep that shape.

**Per-backend mapping.**

- **GTK.** Today's constructor hard-codes `gtk::FileChooserNative::new(Some("Select File"), …, gtk::FileChooserAction::Open, Some("Open"), Some("Cancel"))` and caches the created chooser in a `RefCell<Option<FileChooserNative>>`. `PickFolder` passes `gtk::FileChooserAction::SelectFolder` with title "Select Folder" and accept label "Select Folder"; the cached chooser is dropped and re-created when the mode changes, because a `FileChooserNative`'s action cannot be changed after construction. **Update (B-469, 2026-09-24).** The lane now builds a `gtk::FileDialog` per invocation — `open` for `OpenFile`, `select_folder` for `PickFolder`, accept labels "Open"/"Select Folder" — after GTK 4.10 deprecated `FileChooserNative`; the caching description above is the historical design, and the `SelectionChanged` path-or-`None` contract is unchanged.
- **Win32.** `OpenFile` keeps the existing `choose_file_with_dialog` path. `PickFolder` uses `SHBrowseForFolderW` (`Win32_UI_Shell` is already enabled for file drops, B-153) with `BIF_RETURNONLYFSDIRS | BIF_NEWDIALOGSTYLE` and `SHGetPathFromIDListW` for the path. Because `BIF_NEWDIALOGSTYLE` requires an initialized COM apartment, the implementation calls `OleInitialize` on first use and falls back to the classic style when it fails; the result is emitted as the same `SelectionChanged`, with cancel → `None`. The mode is stored per widget and read at click time.
- **Cocoa.** `run_open_panel()` gains the mode: `OpenFile` keeps `setCanChooseFiles: YES` / `setCanChooseDirectories: NO`; `PickFolder` sets files `NO` / directories `YES` (and leaves `setAllowsMultipleSelection: NO`). The registered `ACTION_KIND_FILE_CHOOSER` target reads the widget's stored mode at invoke time; the selected path mapping stays as it is today.

**Mock semantics.** `set_file_chooser_mode` updates the `Ui` spec and the backend copy; a functional test asserts both, the `OpenFile` default, and the wrong-kind guard. This is the oracle the gallery shell consumes (folder pick before any native dialog exists).

**Unsupported-capability rules.** No lane may silently show the wrong dialog: if a backend cannot present a folder picker, the setter (or the invocation) returns `GuiError::UnsupportedCapability("file_chooser_pick_folder")` with the stable identifier, and the gallery's documented fallback (choose a photo and scan its parent folder) applies. The kind guard and capability error are both asserted by tests.

**Delivered (B-237, 2026-09-13).** `FileChooserMode { OpenFile (default), PickFolder }` is public with stable `as_str` identifiers; `WidgetSpec.file_chooser_mode`/`with_file_chooser_mode` and `Ui::set_file_chooser_mode` validate the `FileChooserDialog` kind. Mock records the mode (unit `set_file_chooser_mode_round_trips_and_rejects_non_chooser` + functional `functional_file_chooser_mode_round_trips_on_mock`); GTK stores the mode per widget, reads it at dialog time, and re-creates the cached `FileChooserNative` when the mode changes (`SelectFolder` + "Select Folder" labels) — superseded by B-469's `gtk::FileDialog` per invocation; Win32 persists the mode in an `NATIVE_GUI_FILE_CHOOSER_MODE` property, routes `PickFolder` through `SHBrowseForFolderW` (`BIF_RETURNONLYFSDIRS | BIF_NEWDIALOGSTYLE` with an `OleInitialize` guard and classic fallback, PIDL freed with `CoTaskMemFree`), and keeps `GetOpenFileNameW` for `OpenFile` (runtime test `file_chooser_mode_round_trips_and_selects_the_folder_picker` covers the property, the picker seam, and the kind guard); Cocoa parameterizes `run_open_panel(mode)` with `canChooseFiles`/`canChooseDirectories`. The new `Win32_UI_Shell_Common` windows-rs feature carries `BROWSEINFOW`. Docs: widget-reference mode bullet + this note + CHANGELOG.

**Test plan.** Shared: builder/default/setter unit tests plus a functional round-trip. Win32: runtime test asserting the stored mode and that a `PickFolder` click takes the `SHBrowseForFolderW` branch (the modal dialog itself is not opened in CI — the branch is selected through a testable seam, for example a mode-aware helper the test calls directly). GTK: CI-lane check plus a headless smoke note; the chooser re-creation on mode change is compile-checked only from Windows, so the Linux lane owns its smoke. Cocoa: cross-target check plus a compile-time unit test for the mode-to-panel mapping; live smoke outstanding. Docs: `docs/reference/widget-reference.md` FileChooserDialog section.

#### 10.4 Shell command layer and native decorations (PG-112, B-240) — delivered 2026-09-13

**Design.** The gallery shell keeps application concerns out of the native binary the same way `file_manager_core` and `paint_shell_core` do: `apps/native-gui-examples/examples/common/photo_gallery/shell.rs` owns the folder root, the paging math, and every user intent. `ShellCommand` covers open-folder/open-album, rescan, page navigation, page-row selection, search, filter, sort, descending toggle, and the "Recently Modified" collection; `ShellState::apply` mutates `GalleryModel`, clamps paging against the *visible* projection (a filter can leave fewer pages than the library has, which the model's photo-count clamp cannot see), and returns `ShellEffects { scan, dirty }` — the host owns the `PhotoSource` and the cancel token, so the state layer stays filesystem-free. The same state renders the shell (`title`, `status_line`, `page_label`, `page_names`) and owns the combo tables (`FILTER_LABELS`/`SORT_LABELS` with `filter_for_index`/`filter_index`/`sort_for_index`/`sort_index` round-trips), the collections tree (`collection_items`/`collection_for_row` mapping flattened tree rows to commands), and the `places()` well-known-folder list. `PhotoSource::collect` was added as the populated counterpart to `scan` (which now delegates) because the counting-only walk could not feed a model.

**Scope split.** The row as filed bundled the shell with the paged thumbnail grid and the inspector; on 2026-09-13 it was split (per the backlog claiming rules for over-large items): B-240 delivered the command layer, menus, toolbar, sidebar, page list, and status bar, and B-315 owns replacing the page list with scrollable row containers of fixed-size `Image` tiles, the `ImageFit` wiring, and the inspector pane. Win32/Cocoa/GTK runtime reflow polish stays with B-209; this row is compile-verified on the Win32 and GTK lanes plus the Mock suite.

**Grid (B-315, delivered 2026-09-13).** The page list was replaced by a scrollable 4 x 3 grid of fixed 160 x 120 `Image` tiles (one row container per `GRID_ROWS`, `GRID_COLUMNS` tiles each, `DEFAULT_TILES_PER_PAGE` derived from both). `ShellState::tile_fit` defaults to `Cover` and the View menu offers Cover/Contain/Fill through `ShellCommand::SetTileFit`. Selection is painted as an accent background because no border API exists; tiles opt into focus (B-235) so click and Enter/Space both select by page row. Thumbnails come from the PG-111 pool (cache under the app data dir, generation bumped per scan, stale results filtered by `fresh_results`), and results are drained on the pool's task-progress events instead of polling; a tile stays hidden until its thumbnail is ready. The walkthrough asserts grid paging, tile selection, and fit tracking; the inspector pane moved to B-316.

**Evidence rules (PG-100).** A stored spec is not evidence, and a compile-only pass is not parity. PG-101/102/103 each ship Mock tests, Win32 runtime tests (the lane this host can run), and the GTK/macOS smoke steps the `test-matrix` skill records for the Linux and macOS lanes. If a lane cannot deliver a promised mode, it returns the typed capability error and the gap is listed in the row's result — never silently approximated.

**Non-goals.** Native multi-select for the chooser; save dialogs; per-dialog filter lists; typed image resources (`ImageFit` consumes whatever `image_source`/B-125 provides, and DPI-variant assets stay B-125's scope); Canvas-based tile rendering (the gallery uses real `Image` widgets, per the PRD's no-custom-drawing rule). Deeper `TreeView`/`Image` work (B-266, B-125) is untouched.

### 11) PropertyGrid typed property model (PG-001, B-072)

**Scope.** The Rust-owned model behind the future `property-grid` feature (architecture target: `PropertyGridBackend` + typed facade, decided by the ADV-002 RFC, B-069). This row delivers capability groups P1 (typed property model) and P2 (hierarchy and categories) only: no widget, no backend method, no editor rendering. P3 editors (B-074) and the P4/P5 mutation/validation contract (B-073) build on this model. `crates/native-gui-core/src/properties.rs` is always compiled, like `focus.rs`/`theme.rs`, because it has no engine dependency; the planned `property-grid` Cargo feature gates the facade, not the model.

**Identifiers.** `PropertyId(u64)` is minted by the model and never reused: nodes keep their id across expansion changes, projection modes, removal of siblings, and serde round trips, so selection, validation errors, and later editor state can reference ids safely. Insertion re-scans for the next unused id, so even a crafted deserialized model cannot alias ids; `PropertyModel::validate` enforces uniqueness.

**Values and editors (P1).** `PropertyValue` covers the portable set: `Text`, `Bool`, `Int(i64)`, `Uint(u64)`, `Float(f64)`, `Enum { selected, options }`, `Flags { selected, options }`, `Color` (the shared RGB type), `Date` (ISO text), `Path`, and `Aggregate(Vec<PropertyValue>)` for editor-defined composites (range, point, rect). `PropertyEditor` names the matching editor family: `Text`, `Checkbox`, `Choice`, `Numeric`, `Slider`, `Color`, `Date`, `Path`, `Composite`. Every value/editor pair is compatibility-checked (`PropertyValue::is_compatible`); an incompatible pair is rejected at insertion and mutation time with the typed `PropertyError::IncompatibleEditor` — never accepted and repaired later. Value invariants (enum index in range, flag indices sorted/unique/in range, non-empty date/path/aggregate, finite floats, non-empty text for date/path) are enforced on the same paths and re-checked by `validate`.

**Hierarchy and categories (P2).** The model is an arena: roots in insertion order, each node with an optional parent and ordered children. Categories are ordinary group rows (`PropertyNodeKind::Category`) that carry no value; properties may nest under anything (child properties under a property are legal), which P3 editors and P9 extensibility rely on. A parent must already exist — `PropertyError::MissingParent` otherwise. Expansion state is a per-model collapsed set with default-expanded semantics; `PropertyModel::rows(ProjectionMode)` walks the tree in order and skips collapsed subtrees. `ProjectionMode::CategoryFree` is the flat inspector view: category rows are omitted and their children surface at the category's depth, while `Categorized` (the default) emits the group rows. Both modes return the same node ids for the same expansion state.

**Serde.** The public types derive `Serialize`/`Deserialize` for state serialization (P10) and fixtures; `PropertyModel::validate` is the deserialization contract — it rejects duplicate ids, dangling parents, inconsistent child lists, unreachable nodes, cycles, category values, and invalid value/editor pairs, so a hostile or stale document fails typed instead of rendering nonsense.

**Test plan.** In-module tests: add/get/parentage (missing parent rejected), id uniqueness and stability across removal, incompatible value/editor rejection on add and set, category value rejection, value invariants (enum/flags/float/date/aggregate), expansion (default, nested collapse, unknown id), projection semantics (both modes, collapsed categories), serde round trip, a hand-written fixture document validated from JSON, and crafted duplicate-id / dangling-parent documents rejected by `validate`.

**Non-goals.** Editors and rendering (P3), ordering/filtering (P8), virtualization and state serialization UX (P10), and every `Ui`/`Backend` method — the facade waits for the B-069 RFC. The P4/P5 mutation and validation contract is specified below and lands as PG-002 (B-073).

**Mutation and lookup (P4, B-073).** `add_property`/`add_category` still append; `insert_property(parent, index, label, editor, value)` inserts at a sibling index (past the end is the typed `InvalidIndex`) and `clear()` drops the whole arena while keeping `next_id` monotonic, so removed ids are never reused. Every node carries UX state next to its value: `enabled` (default true), `hidden` (default false), `read_only` (default false), a `modified` dirty marker, and an app-facing `validation: Option<String>` message, with the setter/query pairs `set_enabled`/`is_enabled`, `set_hidden`/`is_hidden`, `set_read_only`/`is_read_only`, `set_validation`/`validation`, `clear_modified`/`clear_all_modified`, and the model-wide `modified_count`. Hidden nodes and their subtrees are omitted from both projections; `ensure_visible(id)` expands the ancestors root-most first (emitting one `ExpansionChanged` per node that actually expands) and rejects a hidden node with the typed `Hidden` error. `set_selected`/`selected` hold one stable-id selection that is validated against the arena and cleared when its subtree is removed; `activate(id)` is the programmatic double-click/Enter signal.

**Edit paths (P5, B-073).** Two documented paths. The programmatic path (`set_value`) applies immediately, is blocked only by `read_only` (typed `ReadOnly`, no mutation), emits exactly one `Changed` per real value change, marks the node `modified`, and emits nothing for a no-op set. The user-edit path is a two-phase protocol: `request_change(id, proposed)` validates kind, editor/value compatibility, and value invariants, applies the `enabled`/`hidden`/`read_only` gates (`Disabled`/`Hidden`/`ReadOnly` errors), stages a `PendingChange { token, id, previous, proposed }`, and emits `Changing` before anything is committed. Exactly one decision follows: `commit_change(token)` applies the value and emits `Changed`; `deny_change` (veto), `timeout_change` (timeout), and `resolve_change` (default deny) discard the proposal and emit `ChangeDenied { token, id, reason }` with `DenialReason::{Vetoed, TimedOut, DefaultDenied, Superseded, Withdrawn}` mirroring the ADV-002 default-deny vocabulary, so an undecided token can never allow a change. Staging a second request resolves the first as `Superseded`; `remove`/`clear` resolve any pending change under the removed subtree as `Withdrawn`. Tokens are one-shot: replaying a stale token returns `StaleChange` and changes nothing.

**Events and ordering (P5, B-073).** The model appends every state transition to an ordered log (`events()` / `drain_events()` / `clear_events()`): `Added`, `Removed { ids }`, `Cleared { removed }`, `Changing`, `Changed`, `ChangeDenied`, `SelectionChanged`, `Activated`, `ExpansionChanged`, and `ValidationChanged`. The ordering rules are frozen: `Changing` precedes `Changed`; rejected operations emit no events at all (the typed error is the only signal); forced dependent resolutions (`ChangeDenied` for a withdrawn change, `SelectionChanged` for a dropped selection) precede the structural `Removed`/`Cleared` event; and `ensure_visible` emits its expansions root-most first.

**Rows (P4/P5, B-073).** `PropertyRow` additionally exposes `enabled`, `read_only`, `modified`, `selected`, and `validation`, so a renderer can grey out, annotate, or highlight a row without extra lookups.

**Test plan (PG-002, B-073).** Tests named `pg_p4_00x_*` / `pg_p5_00x_*`, per the naming rule in `docs/quality/advanced-controls-test-plan.md` §14, cover append/insert order, subtree removal with stale-id rejection, clear-with-id-retention, set/get guards, the enable/hide/read-only matrix on both edit paths, ensure-visible expansion order, the full change protocol (commit, veto, timeout, default deny, supersede, withdrawal), no-events-on-rejection, the programmatic event rule, selection/activation/expansion ordering, and dirty/validation state.

**Non-goals (PG-002).** Editors and rendering (P3, B-074), multi-selection and columns (P6-P7), sort/filter/batch (P8), and any `Ui`/`Backend` method. Rolling a denied edit back on a native control without losing focus is B-074's contract; the model guarantees only that a denied proposal never changed the stored value or emitted `Changed`.

### 12) `ColorDialog` (NPC-002/003, B-093–B-095)

**Scope.** A portable color-picker dialog with an app-owned data model, delivered data-first: B-093 lands the shared types (`Rgba`, feature-gated nothing — always compiled), B-094 the API/event contract plus Mock, B-095 the native mappings and the example pair. These are **portable composed widgets, not advanced-controls families**: they follow the normal `WidgetKind` pattern (create, configure with `set_*`, invoke through activation, results as events) like `FileChooserDialog`, so the ADV-002 RFC's one-hook rule does not apply and the base `Backend` gains only ordinary widget setters.

**Shared model (B-093/B-094).** `Rgba { r: u8, g: u8, b: u8, a: u8 }` is additive; the existing RGB `Color` stays untouched and conversions both ways exist (`Rgba::from(Color)` with `a = 255`, `Color::from(Rgba)` dropping alpha). `ColorDialogData { initial: Rgba, custom: Vec<Rgba> (capped at 16, wx parity), full_mode: bool (full chooser vs basic palette), show_alpha: bool }` — the shared tier owns the custom palette and echoes it back on accept, so an app can persist it without backend help. `WidgetKind::ColorDialog` + `WidgetSpec.color_dialog_data`, `Ui::set_color_dialog_data(widget_id, data)` (kind guard `UnsupportedWidget("set_color_dialog_data")`), and activation through the existing activate path.

> **Landed (B-093, 2026-09-16).** The shared foundation ships in `crates/native-gui-core/src/pickers.rs` (always compiled): `Rgba` with `From<Color>`/`From<Rgba>` conversions, `ColorDialogData` with the 16-entry `push_custom` cap, `validate`, and `remember_accepted`, plus the font types below, all serde-serializable with typed `PickerError`/`PickerResult` validation. 10 in-module tests cover conversions, the cap (including a crafted over-cap document), range validation, clamping, and preference round trips.
>
> **Landed (B-094, 2026-09-16).** `WidgetKind::ColorDialog` + `WidgetSpec.color_dialog_data` (+ `with_color_dialog_data`), `Ui::set_color_dialog_data` (kind-guarded, palette cap enforced, rejected updates leave the stored preferences untouched), the `Backend::set_color_dialog_data` default that refuses with `UnsupportedWidget("color_dialog")` on unmapped lanes, and the two events (`ColorChanged` preview, `ColorSelected` with `None` = cancelled; an accept refreshes the stored `initial` in the `Ui` dispatch path) are live. Mock owns the reference behaviour, including `MockBackend::inject_color_dialog_result` (preview precedes selection; absent fixture = deterministic cancel). GTK/Win32/Cocoa refuse the kind with the same typed error until B-095 lands their native mappings and the example pair.

**Capability groups and events.**

| ID | Capability group | Minimum portable outcome |
|---|---|---|
| C1 | Data and palette | Initial/current RGBA, up to 16 custom entries round-tripped, deterministic Mock injection |
| C2 | Alpha and full mode | Alpha editing and full-chooser mode, both capability-reported |
| C3 | Preview, accept, cancel | Live preview event where supported; accept emits the chosen color; cancel emits `None`; no silent no-op |

Events (B-094): `UiEvent::ColorChanged { widget_id, color: Rgba }` (live preview, capability-gated) and `UiEvent::ColorSelected { widget_id, color: Option<Rgba> }` (`None` = cancelled). Accept also refreshes `WidgetSpec.color_dialog_data.initial` to the chosen value so reopening starts where the user left off.

**Per-backend mapping and capability identifiers.**

- **GTK4.** `gtk::ColorDialog` (the 4.10 replacement for the deprecated `ColorChooserDialog`) built with `with_rgba`; alpha is native (`color_dialog_alpha` = true). Custom app palette entries are not injectable into the dialog (it tracks its own recent colors), so `color_dialog_custom_palette` returns `UnsupportedCapability("color_dialog_custom_palette")` until the Linux lane proves an approach; live preview is `color_dialog_live_preview` (typed error in the first cut). Full mode is the only mode (`color_dialog_full_mode` = true).
- **Win32.** `ChooseColorW` with `CC_FULLOPEN | CC_ANYCOLOR`; the 16 `lpCustColors` entries map to the shared custom palette (round-tripped). Alpha is unsupported → `color_dialog_alpha`; live preview does not exist (accept-only dialog) → `color_dialog_live_preview`. The native dialog is the full chooser; `full_mode = false` opens it without `CC_FULLOPEN`.
- **Cocoa.** `NSColorPanel` is shared and modeless, so modality is composed: an `NSWindow` sheet hosting the panel content with OK/Cancel and the custom-palette strip; alpha comes from the panel (`showsAlpha`, `color_dialog_alpha` = true once the sheet is verified on the macOS lane, typed error before); live preview fires while the sheet is open (`notify::color` equivalent through the action target); app-injected custom palettes are not supported by the panel → `color_dialog_custom_palette`.
- **Mock.** Data round-trip, injected outcomes (`mock_inject_color_result(widget_id, Option<Rgba>)`), event ordering (preview then selection), cancel semantics, and re-open initial-value rules; deterministic, no OS reads.

**Accessibility.** Dialog title and OK/Cancel labels; the swatch carries an accessible name with the hex value; role `Dialog`; palette entries are focusable with arrow-key traversal where the lane's native control allows it; preview updates do not steal focus.

**Example and test plan.** `gui_widget_color_dialog` + `mock_widget_color_dialog` (runner scripts, Windows capture list, gallery — both wired in B-095). Mock oracle: data round-trip, injected accept/cancel, capability-error assertions per lane identifiers. Win32 runtime test: dialog construction seam, palette round-trip, capability record; GTK CI lane compiles the arm; Cocoa cross-target check plus the macOS smoke as a listed CI step.

**Non-goals.** Eyedropper/screen sampling (B-277), per-format color entry beyond the native controls, palette persistence (app-owned), and any blocking `Ui::show_color_dialog` helper (activation + events is the contract, consistent with `FileChooserDialog`).

### 13) `FontDialog` (NPC-005/006, B-096/B-097)

**Scope.** A portable font chooser with effects, delivered like `ColorDialog`: B-096 shared types + API/events + Mock, B-097 native mappings + example pair.

**Shared model (B-096).** `FontDescriptor { family: String, size_pt: f32, weight: FontWeight, italic: bool }` with `FontWeight { Thin, Light, Regular (default), Medium, Semibold, Bold, Black }` (stable `as_str` ids) — this descriptor is the base the Canvas text work (B-126, DRAW-008) consumes; fallback chains, stretch, and variable-font axes stay out. `FontEffects { underline: bool, strikeout: bool, color: Option<Color> }`. `FontDialogData { initial: FontDescriptor, effects: FontEffects, show_effects: bool, min_size_pt: Option<f32>, max_size_pt: Option<f32>, fixed_pitch_only: bool }` — the shared tier clamps the chosen size to the range before emitting, so range behavior is portable even where the native dialog cannot restrict. `WidgetKind::FontDialog` + `WidgetSpec.font_dialog_data`, `Ui::set_font_dialog_data`, activation through the existing path.

> **Landed (B-093, 2026-09-16).** `FontDescriptor`, `FontWeight`, `FontEffects`, `FontDialogData` (with `validate` and the shared `clamp_size`), and the typed `PickerError`/`PickerResult` set ship in `crates/native-gui-core/src/pickers.rs` next to the colour types; the widget, setters, events, and native mappings remain with B-096/B-097.
>
> **Landed (B-096, 2026-09-16).** `WidgetKind::FontDialog` + `WidgetSpec.font_dialog_data` (+ `with_font_dialog_data`), `Ui::set_font_dialog_data` (kind-guarded, shared range validation, rejected updates leave the stored preferences untouched), the `Backend::set_font_dialog_data` default that refuses with `UnsupportedWidget("font_dialog")`, and the three events (`FontChanged` live preview with the size already clamped, `FontSelected { selection: Option<...> }` with `None` = cancelled, `HelpRequested` for lanes with a help affordance) are live. The `Ui` dispatch path refreshes the stored `initial`/`effects` on accept and re-applies the shared clamp; Mock owns the reference behaviour, including `MockBackend::inject_font_dialog_result` (preview precedes selection, cancel preserves state, absent fixture = deterministic cancel). GTK/Win32/Cocoa refuse the kind with the same typed error until B-097 lands their native mappings and the example pair.

**Capability groups and events.**

| ID | Capability group | Minimum portable outcome |
|---|---|---|
| F1 | Font descriptor | Family, size, weight, italic round-trip; deterministic Mock injection |
| F2 | Effects, range, restrictions | Underline/strikeout/color, min/max size clamping, fixed-pitch filtering, each capability-reported |
| F3 | Accept, cancel, help | Accept emits descriptor + effects; cancel emits `None`; help request is a typed event or a typed capability error |

Events (B-096): `UiEvent::FontChanged { widget_id, descriptor: FontDescriptor }` (live preview where supported), `UiEvent::FontSelected { widget_id, selection: Option<(FontDescriptor, FontEffects)> }`, and `UiEvent::HelpRequested { widget_id }` for the help button where the lane has one (capability `font_dialog_help` otherwise).

**Per-backend mapping and capability identifiers.**

- **GTK4.** `gtk::FontDialog` (4.10) provides family/size/style selection; underline/strikeout/color are not part of it, so the first cut composes effect toggles into the dialog's extra area or returns `font_dialog_effects` (decided on the Linux lane — the identifier is asserted either way). Size range restriction is a shared-tier clamp with `font_dialog_size_range` typed until the lane restricts natively; fixed-pitch filtering is `font_dialog_fixed_pitch` pending the Linux verification.
- **Win32.** `ChooseFontW` with `CF_EFFECTS` (underline, strikeout, color), `CF_LIMITSIZE` (min/max points), `CF_FIXEDPITCHONLY`, and `CF_SHOWHELP` — the strongest lane: `font_dialog_effects`, `font_dialog_size_range`, `font_dialog_fixed_pitch`, and `font_dialog_help` all native; the help button bridges `HELPMSGSTRING` to `UiEvent::HelpRequested`. Weight/style map through `LOGFONT.lfWeight`/`lfItalic`, sizes through tenths-of-point.
- **Cocoa.** `NSFontPanel` + `NSFontManager` are shared/modeless, so the sheet composition applies: panel content plus underline/strikeout/color toggles hosted in a sheet with OK/Cancel; `font_dialog_effects` composes true once smoke-verified; fixed-pitch is `font_dialog_fixed_pitch` (validation hooks exist in `NSFontManager` but need the live lane); help is a non-goal on Cocoa (`font_dialog_help`).
- **Mock.** Deterministic injection (`mock_inject_font_result(widget_id, Option<(FontDescriptor, FontEffects)>)`), clamping behavior, cancel semantics, effects round-trip, and an invariant test that a rejected selection leaves the stored `initial` unchanged.

**Accessibility.** Dialog title, labelled effect toggles, size field with an accessible name including the allowed range, family list keyboard-navigable, and the accept button reads the selected family/size.

**Example and test plan.** `gui_widget_font_dialog` + `mock_widget_font_dialog` (B-097). Mock oracle: round-trip, injection, clamping, capability identifiers. Win32 runtime test: `ChooseFontW` seam, LOGFONT mapping, help bridge; GTK CI compile lane; Cocoa cross-check with the smoke listed.

**Non-goals.** Font enumeration APIs, font download/install, variable-font axes, per-character styling (that is rich text, B-165's decision), and effects beyond underline/strikeout/color.

### 14) `Toolbar` (NPC-007/008, B-098/B-099)

**Scope.** A real toolbar widget with stable tool ids, replacing ad-hoc horizontal `Container` toolbars. T1 model/layout, T2 lifecycle/state, T3 controls/dropdowns/events, T4 DPI/accessibility. Split: B-098 shared model/API/events + Mock, B-099 backend compositions + adoption of `gui_wysiwyg_editor`, `gui_file_manager`, and the data-grid demo.

**Shared model (B-098).**

```rust
pub struct ToolId(pub u64);                     // app-stable, never reused by the model
pub enum ToolDisplay { IconOnly, TextOnly, IconAndText }
pub enum ToolbarOrientation { Horizontal, Vertical }
pub struct ToolSpec {
    pub id: ToolId, pub label: String, pub tooltip: Option<String>,
    pub icon: Option<IconRole>,                 // artprov (B-232) roles
    pub display: ToolDisplay, pub enabled: bool, pub visible: bool,
    pub checkable: bool, pub checked: bool,
    pub radio_group: Option<ToolId>,            // first tool of a group owns the group id
    pub dropdown: bool,
}
pub enum ToolbarItem { Tool(ToolSpec), Separator }
```

`WidgetKind::Toolbar` + `WidgetSpec.toolbar_items`, `Ui::{set_toolbar_items, set_toolbar_orientation, update_tool, set_tool_state}`. Lifecycle rules (T2): ids stay valid across rebuilds and reorders; `update_tool` replaces label/icon/enable/visible in place; programmatic `set_tool_state(id, checked)` never emits activation events; radio groups are exclusive — checking one unchecks the rest of its group with one `ToolToggled` per changed tool; removing a tool cancels its pending dropdown and drops it from the radio group; disabled tools surface as disabled, never silently hidden.

> **Landed (B-098, 2026-09-16).** The shared model ships in `crates/native-gui-core/src/toolbar.rs` (always compiled, exported from the crate root): `ToolId` (application-owned, never copied by the model), `ToolDisplay`/`ToolbarOrientation` (stable `as_str` ids), `ToolSpec` with builders, `ToolbarItem::{Tool, Separator}`, partial `ToolUpdate` patches, and the pure rules every lane must agree on — `validate_toolbar_items` (unique ids, radio groups anchored on a checkable owner), `set_tool_state` (radio-exclusive and silent, returning the changed tools in toolbar order), `apply_tool_update`, and `click_tool` (disabled/hidden consume the click; dropdown beats checkable; checkable toggles; otherwise activate). `WidgetKind::Toolbar` + `WidgetSpec.toolbar_items`/`toolbar_orientation` (+ builders), `Ui::{set_toolbar_items, set_toolbar_orientation, update_tool, set_tool_state}` (kind-guarded; model validation runs before anything is recorded), the `Backend::{set_toolbar_items, set_toolbar_orientation}` defaults that refuse with `UnsupportedWidget("toolbar")`, the five events (`ToolActivated`, `ToolToggled` — one per changed tool, `ToolDropdown`, `ToolHovered`, `ToolContext`), and the deterministic Mock reference (`MockBackend::click_tool`/`hover_tool`/`context_tool`, generic `activate` clicking the first enabled visible tool) are live. GTK and Cocoa refuse the kind and the setters with the same typed error until their lanes compose the native toolbars (B-391/B-392; `toolbar_vertical` stays the capability id for horizontal-only lanes; Win32 landed with B-390 below), and no example pair ships yet — it lands with B-393. Interpretation note: radio-group removal is expressed by sending a replacement list; a list whose members still point at a removed owner is rejected (`UnknownRadioGroup`) instead of silently disbanding the group.
>
> **Landed (B-390, 2026-09-16).** The Win32 lane now composes the real control: `TOOLBARCLASSNAMEW` in list mode (`TBSTYLE_FLAT | TBSTYLE_TOOLTIPS | TBSTYLE_LIST`, `CCS_VERT` for a vertical spec) with one auto-sized text button per row from `TB_ADDBUTTONS`, separators (`BTNS_SEP`), checkable (`BTNS_CHECK`) and exclusive radio (`BTNS_GROUP`) tools, dropdown tools (`BTNS_DROPDOWN`), enable/visible/checked state from the shared rows, and per-tool tooltips through `TBN_GETINFOTIPW`. Clicks arrive as the parent's `WM_COMMAND` with an internal command id mapped back to `ToolId` (ids are never reused inside a session), `TBN_DROPDOWN` and `TBN_HOTITEMCHANGE` bridge through new `WM_BRIDGED_TOOLBAR_*` messages, and `WM_CONTEXTMENU` is hit-tested to the tool under the pointer — all four surface as the shared events, with `pre_dispatch` keeping the model in step with user toggles. `Backend::set_toolbar_items` rebuilds the native buttons; orientation is creation-time only on Win32, so a runtime switch reports `UnsupportedCapability("toolbar_vertical")`. Evidence: runtime test `toolbar_composition_applies_state_and_reports_events` (Windows host). GTK (B-391) and Cocoa (B-392) still refuse the kind until their lanes land, and the example pair stays with B-393.

**Capability groups and events.**

| ID | Capability group | Minimum portable outcome |
|---|---|---|
| T1 | Model and layout | Stable `ToolId`s, icon/text display modes, separators, orientation where the lane supports it |
| T2 | Lifecycle and state | add/remove/update, enable/visible, checkable + exclusive radio groups without activation echoes |
| T3 | Controls, dropdowns, events | Activation, dropdown request, hover, and right-click events with capability reporting |
| T4 | DPI and accessibility | DPI-variant icons (artprov sizes), accessible per-tool names/roles, keyboard traversal |

Events (B-098): `UiEvent::ToolActivated { widget_id, tool_id }`, `ToolToggled { widget_id, tool_id, checked }` (user toggles only), `ToolDropdown { widget_id, tool_id }`, `ToolHovered { widget_id, tool_id: Option<ToolId> }`, and `ToolContext { widget_id, tool_id }`. Menu-based dropdown content is composed by the app with the existing menu API after `ToolDropdown`.

**Per-backend mapping and capability identifiers.**

- **GTK4.** No `GtkToolbar` in GTK4: compose a `gtk::Box` of `Button`/`ToggleButton`/`MenuButton` (dropdown) with `Separator` gaps — the same composition the audit (B-099) already prescribes. Hover via `EventControllerMotion`, right-click via a button-3 `GestureClick`, orientation by switching the box orientation (`toolbar_vertical` = true, cheap). Overflow beyond the box width scrolls/wraps as documented (`toolbar_overflow` typed until the lane decides).
- **Win32.** Native `TOOLBARCLASSNAME` (common controls v6): `TBBUTTON` entries, `BTNS_DROPDOWN`/`TBN_DROPDOWN` for dropdowns, `BTNS_CHECK`/`BTNS_CHECKGROUP` for checkable + radio, `TBSTYLE_SEP` separators, `TBN_HOTITEMCHANGE` for hover, and `WM_CONTEXTMENU`/`NM_RCLICK` for the context event. Vertical orientation is `TBSTYLE_VERTICAL` (`toolbar_vertical` = true). DPI variants select 16/32 px image lists from the artprov rasters.
- **Cocoa.** `NSToolbar` is window-owned and horizontal-only: attach through the window's `toolbar` with identifiers minted per `ToolId`, `NSMenuToolbarItem` for dropdowns, and the retained action target for events. `toolbar_vertical` returns `UnsupportedCapability("toolbar_vertical")` (AppKit has no vertical toolbar); hover/hot-item tracking is `toolbar_hover_events`; overflow is AppKit-owned and reported in the capability record rather than emulated.
- **Mock.** Oracle tests: model round-trip, stable ids across `set_toolbar_items` rebuilds, radio exclusivity with single-toggle events, programmatic state without activation, dropdown/context/hover event injection, disabled-tool behavior, and capability-identifier assertions where a lane gates a feature.

**Accessibility (T4).** Each tool needs an accessible name from `label`/`tooltip`; the container reports role `Toolbar`; keyboard traversal follows the lane's native norms (arrow keys between tools where the native control provides them, otherwise Tab order via the focus model, B-223); dropdowns open from the keyboard where the native control allows (`toolbar_dropdown` gate); icons are never the only accessible name.

**Example and test plan.** `gui_widget_toolbar` + `mock_widget_toolbar` (B-099) demonstrating orientation, display modes, separators, radio groups, a dropdown, and disabled tools; adoption in `gui_wysiwyg_editor`, `gui_file_manager`, and the data-grid demo replaces their ad-hoc `Container` toolbars. Mock oracle as above; Win32 runtime test for `TBBUTTON` mapping, radio exclusivity, dropdown/hover/context notifications; GTK CI lane; Cocoa cross-check with the smoke listed.

**Non-goals.** Docking/ribbon (B-168/B-176), per-tool custom popup rendering beyond menus, drag-to-rearrange in v1 (app-managed through `set_toolbar_items`), and toolbar persistence (app-owned via the model).

## Keyed collection updates (DX-009)

**Problem.** `set_data_list_items`, `set_data_grid_rows`, and `set_tree_items` replace whole
contents, so every model change is a full reload: selection and scroll reset, GTK rebuilds row
widgets, and Win32 empties and refills the list. Apps maintain parallel row-to-identity vectors by
hand (`places_paths`, `tree_paths`, `visible_entries` in the file manager). `Bindings::rows`
(DX-005) already skips the call when the visible rows are unchanged; keyed updates are the second
half — apply only what changed and keep the user's place.

**Proposed model (`RowSet` + `set_rows_keyed`).** One shared vocabulary for the row-based widgets
(`DataList`, `ListView`, `DataGrid`; `TreeView` keeps its flat indented-row contract for this
first cut):

```rust
pub struct RowKey(pub u64);          // application-owned, stable for the row's lifetime

pub struct RowSet {
    pub key: RowKey,
    pub cells: Vec<String>,          // 1 cell for DataList/ListView, N for DataGrid
}

pub struct RowDelta {
    pub inserted: usize,             // keys present in the new set only
    pub updated: usize,              // same key, different cells
    pub removed: usize,              // keys present in the old set only
    pub moved: usize,                // same key, different index
    pub unchanged: usize,            // same key, same index, same cells
}

impl<B: Backend> Ui<B> {
    pub fn set_rows_keyed(&mut self, widget_id: WidgetId, rows: &[RowSet])
        -> GuiResult<RowDelta>;
}
```

**Semantics.**
- **Identity is the key.** `RowKey` is application-owned; the model never mints or reuses one
  (the same contract as `ToolId`, NPC-007). Keys must be unique within a call: duplicates are
  rejected with `GuiError::Backend("duplicate row key")` and the widget keeps its previous rows.
- **Order comes from the caller.** The submitted vector defines display order; a key that keeps
  its cells but changes index counts as `moved`, not `updated`.
- **Cells replace, not merge.** An `updated` row's cells are written verbatim.
- **A no-op call is free.** Equal keys, order, and cells produce an all-zero `RowDelta` and no
  backend call at all — the DX-005 contract extended from vector equality to diff emptiness.
- **Rejection is non-destructive.** A rejected call (duplicate keys, unknown widget, wrong kind)
  leaves the previous rows and selection untouched.

**Selection and scroll preservation.**
- The widget keeps the *selected key*, not the index. After an apply, the selection follows the
  key: an index change emits one `SelectionChanged { index }` carrying the new index; a removed
  key clears the selection and emits one `SelectionChanged { selected: None, index: None }`.
- With multi-select (`set_selected_indices`), surviving keys keep their membership; removed keys
  are dropped, and `MultiSelectionChanged` is emitted only when the index set actually changed.
- Scroll keeps the *anchor key*: the library remembers the topmost visible key where the backend
  can report it and re-anchors it after an apply, clamping if the anchor was removed. A lane that
  cannot report the anchor returns the typed
  `GuiError::UnsupportedCapability("scroll_anchor")` and skips re-anchoring instead of guessing.

**Per-lane mapping.**
- **Mock.** Reference implementation: rows plus the selected key live on the spec, and the diff
  is computed by shared code so every lane agrees on semantics.
- **GTK4.** A keyed `ListStore::splice` per contiguous run for `ListView`/`DataList`/`DataGrid`;
  `ListBox` row widgets are reused for `updated`/`moved` rows and created/dropped only for
  `inserted`/`removed`. Re-anchor with `scroll_to` using the anchor row's `index()`.
- **Win32.** A list box has no per-item patch: `inserted`/`removed` rebuild `LB_*` items, while
  `updated` rows rewrite their item text in place (`LB_DELETESTRING` + `LB_INSERTSTRING`) so
  `updated` and `moved` never reflow. `LB_SETCURSEL` restores the selected key's index and
  `LB_SETTOPINDEX` restores the anchor; an owner-drawn `DataGrid` rebuilds cell storage only for
  changed rows.
- **Cocoa.** `NSTableView` insert/remove/reload rows inside `beginUpdates`/`endUpdates`, with
  selection restored through `selectRowIndexes:byExtendingSelection:`; the flat first-cut
  `NSOutlineView` applies the same diff to its row list.
- **Capability notes.** No lane may silently reset selection or scroll: a lane that cannot
  preserve one reports the typed capability above and still applies the delta.

**Non-goals (v1).** No virtualized or lazy row providers (the PG-004 VirtualList foundation is
their eventual home), no per-row composite widgets (rebuilt rows stay until a container-row API
exists), no animations, and no nested keyed `TreeView` children (the indented first cut stands
until the TreeView deepening, B-266).

**Acceptance criteria and evidence.** The Mock oracle proves insert/remove/update/move/keep
deltas, duplicate-key rejection, selection-follow, selection-clear, multi-select filtering, and
the free no-op. `apps/native-gui-examples/examples/rowset_prototype.rs` (this design's Mock-only prototype, following the
B-120/B-121 pattern) is the executable specification: pure-Rust diff and selection rules plus a
`MockBackend` `DataList` application with unit tests. The implementation row is filed after this
design is reviewed; no native code lands before then.

**Open points for review.** (1) Clearing a removed selection needs a shared `clear_selection`
accessor — `set_selected_index` only sets an index, which is why the prototype reports the clear
without writing it. (2) The anchor-query shape (`Ui::visible_anchor(widget_id)`) and the exact
capability identifier (`scroll_anchor`) should be frozen with the implementation row. (3) `RowKey`
is a `u64` payload because every in-repo consumer can key rows numerically; a generic
`RowSet<K>` can follow if adopters need string keys.

**Implementation status (landed 2026-09-25, B-396).** The reviewed model is in the shared
library: `RowKey`/`RowSet`/`RowDelta` plus `diff_rows` in `crates/native-gui-core/src/widgets.rs` (string cells,
duplicate keys rejected with `GuiError::Backend("duplicate row key")` before anything is
classified). `Ui::set_rows_keyed` serves `DataList`/`ListView`/`DataGrid` (guarded by the
`WidgetProperty::KeyedRows` row) and applies through the existing population setters, so every
lane keeps one write path; `TreeView` keeps its flat contract this cut. The open points are
frozen as `Ui::clear_selection` (`WidgetProperty::ClearSelection`), `Ui::visible_anchor`
(`WidgetProperty::VisibleAnchor`, backend index mapped to the application key) and the
`Ui::selected_row_key` query. Selection and scroll stay keyed: `set_selected_index` /
`set_selected_indices` map their indices to keys while keyed rows exist, an apply follows the
surviving keys (an index move writes the new index and emits one `SelectionChanged`; a removed
key clears through `clear_selection` and emits the clear shape), multi-selection is filtered and
reported through `MultiSelectionChanged` only when the index set changed, and the scroll anchor
re-anchors through the backend's `scroll_anchor` capability — skipped rather than guessed where a
lane cannot report it. The keyed bookkeeping (`keyed_rows`, `keyed_selection`) lives in `Ui`, not
`WidgetSpec`, so the spec/native-record mirror invariant stays exact; a lane that cannot clear a
selection reports the typed `UnsupportedCapability("clear_selection")` before the rows change.
Mixing the plain population setters with keyed applies resets the diff baseline. Mock is the
reference lane (rows, selection, anchor fixture plus scroll recorder, clear recorder); the native
mappings and example adoptions are follow-up rows.

## Spec-based widget creation (B-400)

**Problem.** `Ui::create(kind, text)` covers the common case, and the `set_*` accessors update a
widget after creation. Some capabilities exist only at creation time: Win32's `CCS_VERT` decides a
toolbar's axis when the native control is created, and creation-time presentation (size, position,
background, selected index, toolbar items) is cheapest applied in the same `WidgetSpec` the
backends already consume inside `create_widget`. `gui_widget_toolbar` could previously only report
the typed `toolbar_vertical` refusal, because the public API offered no way to pass the orientation
at creation.

**Design.** One additive entry point on `Ui`:

```rust
impl<B: Backend> Ui<B> {
    /// The `Ui` allocates the identifier; `configure` may set any
    /// `WidgetSpec` field before the backend creates the widget.
    pub fn create_with(
        &mut self,
        kind: WidgetKind,
        configure: impl FnOnce(&mut WidgetSpec),
    ) -> GuiResult<WidgetId>;
}
```

- `create` stays as the shorthand and is implemented in terms of `create_with`.
- The allocated id is authoritative: a closure write to `spec.id` is overwritten, so `Ui`
  bookkeeping cannot be desynchronized.
- The spec flows to `Backend::create_widget` exactly as it does today, so no backend changes are
  needed: each lane already reads orientation, items, colors, geometry, and selection from the
  spec at creation (Win32 `CCS_VERT`, GTK composition, Mock record, Cocoa mapping).
- The `set_*` accessors remain the live-update route; creation-time-only capabilities keep their
  existing typed `UnsupportedCapability` errors when requested later (Win32 `toolbar_vertical`).

**Acceptance.**

1. Mock round trip: every configured field arrives in the backend's recorded spec, and the id is
   the one the `Ui` allocated.
2. One native lane: a Win32 toolbar created with `toolbar_orientation = Vertical` carries the
   `CCS_VERT` style.
3. `gui_widget_toolbar` builds its vertical variant through the new entry point instead of
   attempting the runtime switch.

**Open points for review.** (1) Whether `create_with` should grow an attach-time variant —
parenting via `spec.parent` already works and `attach` remains the declarative route.
(2) Caller-chosen ids (persistent layouts) would move id authority into a registry; not planned.

## Container gap and padding (DX-006b, B-389)

**Problem.** Flow containers space their children with a fixed 8 px gap on the Win32
auto-layout lane, GTK boxes carry the toolkit default, and the layout tree starts from
`Style::default()`. An app that wants tighter or airier spacing has to switch from `ui!`
to the dynamic `Node` path (which owns flexbox `gap`/`padding` on the layout style) or
drop to per-lane code - the exact fallback the declarative path exists to avoid. The
DX-006 attribute vocabulary maps one-to-one onto `Ui::set_*` calls and no runtime setter
existed, so `gap`/`padding` were deferred (B-389).

**Design.** Two shared runtime properties, uniform in logical pixels (one value for both
axes / all four sides; the axis-pair `Node::gap(width, height)` stays the layout-level
option):

```rust
impl<B: Backend> Ui<B> {
    /// Spacing between a flow container's children (`Container`, `GroupBox`).
    pub fn set_container_gap(&mut self, widget_id: WidgetId, gap: i32) -> GuiResult<()>;
    /// Inset between a flow container's edges and its flow children.
    pub fn set_container_padding(&mut self, widget_id: WidgetId, padding: i32) -> GuiResult<()>;
}
```

- Model: `WidgetSpec.container_gap` / `container_padding` (plus `with_container_gap` /
  `with_container_padding` builders so `Ui::create_with` can configure them at creation)
  and `WidgetProperty::{ContainerGap, ContainerPadding}` rows restricted to `Container`
  and `GroupBox` - `SplitPane` keeps its ratio semantics, and other kinds report the
  typed `UnsupportedWidget` error through the shared applicability table.
- Negative values clamp to 0: the shared error set has no "reasonable but odd input"
  variant, and clamping is the documented behavior.
- `Ui` keeps the layout tree in sync exactly like `set_container_direction`
  (`style.gap` on both axes, `style.padding` on all sides) so `compute_layout` and the
  imperative API agree.
- Per-lane mapping: GTK sets the container box's `spacing` and adds a CSS padding class;
  Win32 replaces the fixed `AUTO_LAYOUT_GAP` with the stored gap and insets the content
  box by the padding in `layout_plan` (reflow on change); Mock records the spec;
  position-driven lanes (Cocoa) need only the layout sync because children receive
  computed positions - the same contract as `set_container_direction`.

**`ui!` attributes.** `gap: <i32 expr>` and `padding: <i32 expr>` map onto those setters,
so static trees get spacing without dropping to `Node`:

```rust
native_gui::ui! { ui =>
    window root: "Spaced" => {
        container panel (gap: 12, padding: 16): {
            label first: "One",
            label second: "Two",
        },
    }
}
```

**Acceptance.** (1) Mock round trip: both setters store the spec value, clamp negatives,
and the wrong-kind caller gets the typed error. (2) `ui!` doctest plus a Mock test
asserting the attributes reach `WidgetSpec`. (3) Win32 planner test: the gap spaces flow
children and the padding insets the box. (4) GTK test: box spacing follows the gap and
the padding class carries the CSS value. (5) The DX-006 research note records the
delivered vocabulary.

**Open points.** (1) Per-axis gaps (width/height pairs) remain `Node`-only until an app
needs them; the uniform API keeps GTK's single `spacing` honest. (2) Padding is uniform;
per-edge layout `Rect` values can follow the same pattern if a layout wants them.

## `TextInput` completion (INPUT-001, B-267)

**Scope.** A filtered suggestion list for `TextInput`: static items with keyboard
navigation (Up/Down/Enter/Escape), commit/dismiss events, and a typed
`UnsupportedCapability` where a lane cannot comply. The shared model, API, events, and
the deterministic Mock land in B-267 (this section is its doc-first decision record);
the GTK/Win32/Cocoa native mappings and the demo are per-lane follow-ups.

**Provider model decision - static items first.** `Ui::set_text_completion_items(id,
&[String])` carries a materialized list, and that is deliberate:

1. `WidgetSpec` is a flat `Clone + PartialEq` value that the Ui clones into the
   backend's native record (the Mock stamps it verbatim, the Mac platform tests
   iterate it). A `Box<dyn Fn>` provider would break cheap cloning and equality,
   smuggle a captured environment into records that are otherwise plain data, and
   force a lifetime/object-safety story into a serde-adjacent struct.
2. Every audited native API consumes a *materialized* source anyway: GTK
   `GtkEntryCompletion` binds a `GtkListStore`, Win32 `IAutoComplete` binds an
   `IEnumString`, Cocoa `NSComboBox`/completion sessions bind an array of labels. A
   callback provider would be re-materialized per keystroke on every lane - that is
   the application's filtering job, not the control's.
3. The model-backed/remote provider stays an explicit future option: a
   `Ui`-thread query path (`set_completion_provider`) can be added without changing
   the static path, and would be filed as its own row when an app needs
   remote or very large corpora.

**Filtering is lane-owned; the item list is shared.** The lane filters the stored
list for the current text - case-insensitive `starts_with` on the trimmed query by
default - and owns its popup, so keystroke latency never round-trips through the
shared model. An empty list means completion is off. `TextInput` is the only kind in
the `WidgetProperty::TextCompletion` row; other kinds report the typed
`UnsupportedWidget("set_text_completion_items")`. The setter is transactional
(B-505's contract): the shared spec records the list only after the lane accepts it,
and a lane without a mapping reports `UnsupportedCapability("text_completion")` with
the model unchanged.

**Popup ownership and IME interaction (B-225).** The popup hangs off the text
control and is lane-owned, but the interaction contract is shared:

- Up/Down move the highlighted row; Enter commits exactly one
  `UiEvent::SuggestionSelected { widget_id, text }`; Escape (or a click elsewhere)
  collapses the popup and reports `UiEvent::SuggestionDismissed { widget_id }`;
  clicking a row commits like Enter.
- At most one of the two events fires per popup session - a selection implies the
  dismissal and must not be followed by a spurious `SuggestionDismissed`.
- While an IME composition is active (B-225 `CompositionChanged` preedit), the
  popup must not consume Enter/Escape or the navigation keys: those belong to the
  composition session, so the lane either hides the popup or keeps it
  non-interactive until the composition commits or cancels.
- A commit is a notification, not a model write: the application applies the
  accepted text through `Ui::set_text` (unlike `ColorSelected`, where the Ui
  remembers the accepted value because the dialog persists preferences).

**Shared model landed (B-267).**

| Piece | Where |
|---|---|
| `WidgetSpec.completion_items` + `with_completion_items` builder | `crates/native-gui-core/src/widgets.rs` |
| `WidgetProperty::TextCompletion` row (TextInput only) | `crates/native-gui-core/src/widgets.rs` |
| `Ui::set_text_completion_items` (transactional; spec records only after the lane accepts) | `crates/native-gui-core/src/ui.rs` |
| `Backend::set_text_completion_items` default = `UnsupportedCapability("text_completion")` | `crates/native-gui-core/src/ui.rs` |
| Events `SuggestionSelected { widget_id, text }` / `SuggestionDismissed { widget_id }` | `crates/native-gui-core/src/events.rs` |
| Mock storage + fixtures `inject_suggestion_selected` / `inject_suggestion_dismissed` (typed refusal on non-`TextInput`s) | `crates/native-gui-mock/src/lib.rs` |

**Per-lane mapping plan.**

- **GTK4** (B-532): `GtkEntryCompletion` on the entry (`set_completion`) over a
  `GtkListStore` with one text column; inline completion off by default; the
  completion's `match-selected` bridges to `SuggestionSelected`; Escape and an
  empty match set bridge `SuggestionDismissed`. Capability id `text_completion`.
- **Win32** (B-533): shell `IAutoComplete` (`ACO_AUTOSUGGEST`, an `IEnumString`
  over the stored list) with a commit callback; where the shell control cannot
  report dismissal, the lane documents the gap instead of guessing, and may fall
  back to a subclassed popup if the event contract requires it.
- **Cocoa** (B-534): `NSTextField` completion through the field-editor's
  `completions(forPartialWordRange:...)` / `NSComboBox`-style popup, with
  `controlTextDidEndEditing`-adjacent hooks for the dismissal; refused as
  `UnsupportedCapability("text_completion")` until then.
- **Mock** (landed): stores the list, refuses non-`TextInput`s, and scripts both
  events; capability-identifier errors stay typed.

**Acceptance (native follow-ups).** Per lane: a runtime test proving filtered
matches, keyboard commit/dismiss with the exactly-one-event rule, and the IME
guard during composition (B-225); the Mock tests stay the oracle. `gui_controls_lab`
(or a focused pair) demonstrates static items once a lane is live (B-535).

**Non-goals.** Model-backed/remote providers in v1 (documented hook only),
multi-column/tree completions, inline "ghost text" completion, per-item icons, and
multi-word/fuzzy matching beyond the lane's native filter.

## Layout invalidation boundary (PERF-006, B-521)

**Problem.** `Ui::compute_layout` re-derived the whole tree on every pass. It
re-measured every leaf through `Backend::natural_size`, re-wrote `min_size` for
every node, `set_style`d the root and every re-seeded leaf (clearing
per-node layout caches and forcing a full-tree recompute), and then pushed
`set_size`/`set_position` for every widget. A one-branch change therefore cost
O(N) backend FFI calls plus an O(N) layout recompute - the asymptotic layout risk
identified by the 2026 architecture review.

**Design: strict topological dirty flags.** `Ui` keeps a
`layout_dirty: HashSet<WidgetId>` of branch roots whose subtree must be
(re)seeded at the next pass.

- **Invalidation is O(D).** `Ui::invalidate_layout(id)` walks the parent chain
  and stops at the first ancestor already scheduled for a subtree recompute:
  that ancestor's walk subsumes this widget, so the schedule stays
  ancestor-free and one invalidation costs O(D) parent hops in the depth of the
  invalidated branch - never a whole-tree scan.
- **Seeding is bounded to the invalidated branches.** The pass walks each
  scheduled branch once (via `children_index`, PERF-007's adjacency) and
  applies the pre-existing seeding rules there: `min_size` resets, and leaf
  natural sizes for the axes that are still `Dimension::auto` (the exact old
  conditions, so a value is still applied only once per axis per node).
- **Backend measurement is demand-driven.** `Backend::natural_size` is only
  queried when a leaf still has an auto axis in a branch being seeded; clean
  branches are never re-measured.
- **Style writes are value-guarded.** Every style write (root sizing,
  window-child fill nudge, seeding) compares first and skips no-op writes, so
  clean branches keep their layout caches and the layout engine recomputes only nodes whose
  styles or inputs actually changed.
- **Geometry application is change-guarded and component-wise.** The pass still
  reads the computed layout of every node (the layout engine can shift siblings of a
  changed branch), but writes `set_size`/`set_position` only for the widgets
  whose values differ from the last applied pass; a non-positive computed size
  is skipped exactly like the pre-existing `set_size` validation refused it. An
  unchanged pass performs no measurements and no writes.

**Invalidation sites.** A branch is scheduled when its seeding inputs can
change: `create_with` (new node), `attach`/`reparent` (a leaf's row-parent rule
depends on its parent's direction) and `set_container_direction` (children may
still carry an auto axis that the new direction seeds). Content setters do not
schedule a branch: the seeding rule applies a natural size only on the
auto-to-length transition, so a content change never re-seeds an already-seeded
axis - the pre-B-521 pass behaved the same way. Scheduled entries outside the
passed root's subtree stay scheduled for their own pass (multi-window passes
cannot consume each other's branches), and `remove` drops a torn-down widget's
entry.

**Acceptance.** (1) Mock bound tests: an unchanged pass performs no
`natural_size` probes and no geometry writes; adding one leaf probes exactly
that leaf; the schedule stays ancestor-free (marking a descendant of a
scheduled branch adds no entry); after a pass no node is layout-dirty and a
repeat pass writes nothing ("recomputed once"). (2) The existing layout,
example, and walkthrough suites still produce identical geometry (the pass's
observable outputs are value-identical). (3) Win32/GTK compile lanes stay
green.

**Non-goals.** Incremental per-subtree layout compute (layout computes from the
root by design; the caches bound the internal work), sub-pixel geometry
diffs (values are compared after the same `as i32` conversion the write path
used), and any public API change.

## Tree-grid data widget (CAP-013, B-166)

**Problem.** The wx audit's `treelist` row asks for hierarchical multi-column
rows: a tree whose nodes carry several attribute columns, with
selection/expansion, sorting, and virtualized updates - "needs a tree-grid
model or explicit composition contract; neither indented TreeView rows nor a
flat DataGrid is equivalent" (`docs/audits/wxwidgets-sample-audit.md`). The two
shipped shapes bracket the contract without meeting it: `TreeView`
(`TreeItem { label, children }`) flattens to indented single-column rows with
no expand/collapse state to drive, and `DataGrid` renders a flat row-major
grid with no hierarchy. The 2026-09-24 `ListView` decision landed the shared
column vocabulary (`ColumnSpec`, `list_columns`/`list_rows`, WINWIDGET-012 /
B-528) as flat rows, and the section above records that the tree-grid and
`TreeView` deepening (B-266) designs adopt the same type. This section records
the CAP-013 audit and decision: composition contract or a new shared
tree-grid model.

**Audit of the landed surfaces.**

- `TreeView` model: `TreeItem` label + children stored whole on the spec; Mock
  records it, GTK and Win32 flatten through `TreeItem::indented_rows()` into a
  `gtk::ListBox` / Win32 `LISTBOX` (indentation is literal leading spaces),
  and Cocoa's `NSOutlineView` keeps children but auto-expands all of them
  (`expandItem:nil expandChildren:YES`), with runtime evidence Mac-gated.
  Expansion state, per-node identity, columns, and sorting are absent from the
  shared model; selection is a flat visible-row index (`SelectionChanged` /
  `MultiSelectionChanged`), so any expansion change renumbers selection.
- `DataGrid` model: `data_grid_rows` (eager) plus the virtual `DataGridModel`
  (`row_count`/`col_count`/`value_at` with the attr/editor/renderer/span
  hooks) and B-031's selection/activation events; row height, column width,
  frozen panes, and cell selection are per-widget metadata. Flat by
  construction, and its lane painting on Win32 is already custom.
- Columned list: `ColumnSpec` + `list_columns`/`list_rows` (B-528) is the one
  shared column vocabulary; the native mappings (B-562/B-563/B-564) are still
  open, and the contract carries flat rows only.
- Row identity: DX-009 (`RowKey`, `RowSet`, `set_rows_keyed`) covers
  `DataList`/`ListView`/`DataGrid`; `TreeView` is outside the keyed contract,
  so nothing today can address a tree node stably across updates.
- Sorting: no widget exposes a shared sort model, sort metadata, or a sort
  event; apps sort their row sets and re-apply (the file manager and photo
  gallery are the reference applications).
- Virtualization: only `DataGridModel` is virtual; row widgets store eager
  `Vec`s. Demo-scale data (hundreds of rows) is fine, but there is no bound
  for unbounded trees.
- Events: no `UiEvent` reports expansion or sorting; `Activated` reports a
  flat row index.

**Decision (2026-09-25).** CAP-013 is delivered as an explicit composition
contract over `TreeView` + columned `ListView` + `DataGrid`, not as a new
`WidgetKind` in v1. The honest reasons: (a) the only documented demand is the
single audit row plus a file-manager aspiration - no adopter scenario has
needed columns on a hierarchy yet; (b) the column vocabulary landed one day
ago and its native mappings are open, so a tree-grid model would be designed
against cells that do not render on three lanes yet; (c) Win32 has no native
tree-grid control (its `DataGrid` paint path is custom), so a tree-grid widget
would be the repo's first fully custom-drawn control on the lane that costs
the most - a sized commitment that needs the gate below, not an opportunistic
first cut; (d) B-266 already owns the hierarchy work (real expand/collapse
plus per-node identity in `TreeView`), and a tree-grid model should extend
that landed hierarchy instead of racing it.

**Composition contract (normative).** The recipe the docs and examples must
follow until the revisit gate opens:

1. Identity: the app assigns a `RowKey` per node (DX-009 contract: stable,
   application-owned, never minted by the model) and owns the parent/child
   map plus the expanded set.
2. Visible rows: the app computes the flattened visible projection
   (pre-order, expansion-driven) and applies it with `Ui::set_list_columns` +
   `Ui::set_list_rows`; the landed cell rule holds (missing trailing cells
   render empty, extras are ignored). Updates use `set_rows_keyed` on the
   visible rows so selection re-anchors by key.
3. Depth rendering: the depth is a text prefix in column 0 (two spaces per
   level, mirroring `TreeItem::indented_rows()`'s shipped convention) with the
   app appending an expander glyph where a node has children - the shipped
   `TreeView` carries no glyph either.
4. Expansion: `Activated` on a visible-row index toggles that node's expanded
   state and the app re-applies the projection. Expanded state persists in the
   app, keyed by `RowKey`, so it survives sorting and updates.
5. Selection: selection indices refer to visible rows, exactly like the
   columned list contract; the app maps them back through its visible-row
   table.
6. Sorting: sibling-local and app-owned (stable key, then re-flatten); the
   library offers no sort API, and the contract states that sorting only
   reorders siblings, never across depths.
7. Editable cells: where cells must be edited, the app composes the same
   projection onto `DataGrid` (flat rows + `GridCellEditor`), accepting that
   expansion renumbers rows the same way; the columned list recipe is the
   reference for read-only attribute columns.
8. Scale bound: the target is a visible projection in the order of thousands
   of rows (the eager row model's working range). An app with an unbounded
   model must page or virtualize app-side, or wait for the gated model.

**What composition cannot satisfy (honest).** Virtualized updates for
unbounded trees (no virtual row model exists for list widgets); tree semantics
below the UI layer (all lanes report a flat selectable list, so an assistive
technology cannot announce "expanded, level 2", and no `AccessibleRole`
addition changes what the native controls expose today); library-owned
expansion state or its persistence; lane-native tree affordances (real
expander buttons, keyboard Left/Right collapse/expand, tree-style
type-ahead); and per-cell editing inside a true hierarchy. These remain the
capability delta a future model would close.

**Deferred model sketch (for the revisit).** A `TreeGridModel` trait parallel
to `DataGridModel` (`row_count`/`col_count`/`value_at` over a *visible* row
space, plus `row_key(row)`, `depth(row)`, `has_children(row)`,
`set_expanded(row_key, bool)`), `WidgetKind::TreeGrid`, and an
`ExpansionChanged { widget_id, row, expanded }` event; lane matrix: Cocoa
`NSOutlineView` multi-column (the closest native fit, already the shipped
TreeView base), GTK `ColumnView` + `TreeListModel`, Win32 a custom-painted
grid seeded by the `DataGrid` painter; sorting stays app-owned exactly as in
the composition contract. This sketch is preserved so the gated row starts
from a designed contract rather than a blank page.

**Revisit gate (all four must hold).** (1) Two adopter scenarios the
composition contract cannot express within a sane budget, filed with evidence.
(2) WINWIDGET-012a/b/c landed so columned cells render on every captured lane.
(3) B-266 landed (real hierarchical expansion plus per-node identity in
`TreeView`) so the model extends a landed hierarchy. (4) A capacity review
against the roadmap priority order. Until then the composition contract is the
answer, and no implementation row is filed from this design.

**Acceptance.** This section records the audit and the decision (design-only,
per the wave-4 lane brief); no library surface changes land with it. Mock
conformance for a tree-grid model is explicitly deferred to the revisit gate,
and the composition contract's first end-to-end demonstration belongs to the
app that needs it (the file-manager adoption deliberately deferred by the
B-528 note).

## Docking and workspace layout (CAP-015, B-168)

**Problem / demand.** The wx audit's `aui` row asks for docking, panes,
detachable notebooks, and saved/restored workspace layouts: "Tabs and
SplitPane cover static composition; docking/floating and layout persistence
need a designed window-management API" (`docs/audits/wxwidgets-sample-audit.md`).
Window-state persistence is a planned milestone (M14, P3) tracked by the open
B-269 row. This is an evaluation gate: audit the Tabs / SplitPane / window
surfaces, decide whether composition is sufficient, and record an
implement / defer / composition-only recommendation.

**Audit of the landed surfaces.**

- `Tabs`: pages are attached children in attach order (`attach`), labelled
  through `set_tab_items` (B-349 relabels applied pages), selected by page
  index (`set_selected_index` + `SelectionChanged`); removing a page child
  detaches its native page (B-012 covers the notebook path). There is no
  close affordance, no detach gesture, no tab reorder or overflow menu.
- `SplitPane`: exactly two panes with `split_ratio` 0..=100. GTK maps the
  ratio to a percentage of the allocation (B-546); Win32 ignores the field
  (B-555 is the open row); Cocoa is an `NSSplitView` whose pane frames follow
  the computed layout (ratio unused). No drag-to-undock, no gutter events,
  no more than two panes (nesting is the composition).
- Windows: plain top-level windows with the full lifecycle (`show` / `hide` /
  `remove`), close interception (`set_close_guard`, `CloseRequested`,
  `WindowClosed`) and `WindowResized`; placement through `set_position` /
  `set_size` (Win32 sizes are client sizes, B-548). No owner/transient or
  tool-window semantics (B-161, open), no maximize/minimize/fullscreen API
  anywhere, and no `WindowMoved` event - a user drag of a window is not
  observable, so the app cannot track a floating pane's position without
  re-querying.
- Multi-display: `Ui::displays()` / `DisplayCapabilities` report stable ids,
  physical bounds, work areas, and scale factors (B-158, done), plus a
  `DisplayChanged` event for DPI/monitor changes.
- Persistence: no library serialization of layout or window state.
  `WidgetSpec` is not serde (the small metadata enums are); the established
  pattern is app-owned JSON under `Ui::app_data_dir()` (todo board, gallery
  ratings, the WYSIWYG workspace's tab/MRU store). B-269 remains the row for
  geometry/state capture and restore.
- Reparenting: `Ui::reparent` moves a live widget with cycle/self guards, so
  moving a panel between windows is expressible today.
- Reference composition: `gui_wysiwyg_editor` builds its workbench from
  Containers plus one SplitPane and drives multiple documents through a
  single `Tabs` widget with app-owned switching - the closest thing to a
  workbench shipped today, and it needs no docking model.

**Support matrix.**

| Capability | Shipped state | Verdict today |
|---|---|---|
| In-window dock/floating panes | None; nested SplitPane/Container composition only | Not expressible; needs the model |
| Detachable notebooks (panel to new window) | `reparent` + window create/remove make it app-expressible; no drag gesture, close/detach affordances, or owner/focus semantics (B-161) | Composition, app-effort heavy |
| Floating pane windows | Plain windows with position/size; no owner/transient styles (B-161), no maximize; no `WindowMoved` event | Composition, partial |
| Saved layout of the static surface (ratios, order) | No library persistence; app-owned JSON; `split_ratio` and tab order are plain app data | Composition, app-owned |
| Saved/restored window geometry and state | B-269 open (M14, planned); `displays()` work areas make clamping expressible | Composition now, helper later |
| Restore validation (offscreen/scale clamp) | `Ui::displays()` work areas + scale factors, `DisplayChanged` | Composition, expressible |
| Dock previews, drag-to-dock, drop zones | None | Not expressible; needs the model |

**Recommendation (2026-09-25): DEFER the docking model; composition-only is
the supported answer for v1.** The bounded composition recipe below is the
documented contract; an implementation row is explicitly not filed. Reasons:
(a) no in-repo app submits a docking scenario it cannot compose (the WYSIWYG
workbench and file manager are the references, and both compose fine); (b)
the model's two prerequisites are still open - B-161 owns owner/transient
window semantics and B-269 owns geometry/state persistence, and a docking
design that lands before them would have to re-answer both; (c) the
persistence half needs a designed layout document (a serde-able tree of pane
placements) and a decision on whether the library owns that format, which no
adopter has demanded; (d) the priority order puts the family at M14 (P3,
planned).

**Composition recipe (bounded, honest).** (1) In-window layout: nested
SplitPane/Containers; persist pane ratios and per-tab state as app JSON. (2)
Detach: `reparent` the panel widget into a new top-level `Window` (give each
window its own `Tabs` strip); re-attach closes the detach. (3) Restore: read
the JSON, recreate the widgets, clamp positions against `displays()` work
areas, and re-clamp on `DisplayChanged`. (4) Limits the recipe cannot fix:
no drag gestures or drop previews, no dock hover/target feedback, no
window-moved tracking (no `WindowMoved`), no owner/transient window behavior,
no maximize/minimize, and no library-owned layout schema - an adopting app
owns all of that, and should budget for it.

**Revisit gate (all must hold).** (1) Two adopter scenarios the composition
recipe cannot express within a sane budget, filed with evidence. (2) B-161
and B-269 landed (the model's prerequisites). (3) A designed layout document
(pane tree, ratios, window placement, schema version) and a decision on
library ownership. (4) A capacity review against the roadmap priority order.
Until then the family stays deferred; the composition recipe is the answer.

**Consequences.** Workbench-shaped apps do their own pane bookkeeping, window
placement clamping, and persistence; the shared widget model stays flat; M14
remains Planned behind B-269; and if the gate opens, the section above is the
starting inventory (what exists, what fails, and what the recipe already
pins down).

**Acceptance.** This section records the evaluation, support matrix, and
recommendation (evaluation-only per the wave-4 lane brief); no library
surface changes land with it, and no implementation row is filed until the
revisit gate holds.

## GPU surface capabilities and degradation (CAP-026, B-719)

`Ui::gpu_surface_capabilities()` returns a `GpuSurfaceCapabilities` record;
`Ui::supports_capability(name)` is the string-query convenience for its
standard identifiers (`vulkan_surface`, `metal_surface`, `directx_surface`,
`raw_window_handle`, `diagnostic_placeholder`, `headless_emulation`, and the
derived `gpu_surface`). These flags describe backend host integration, not
whether the application has installed a renderer or GPU driver.

`VulkanCanvas` creation uses `GpuDegradationPolicy::StrictFail` by default.
When `vulkan_surface` is false, `Ui::create` returns
`UnsupportedCapability("vulkan_surface")`. A non-strict policy is attempted
only when the backend advertises `diagnostic_placeholder`, and successful
fallback creation is observable through `Ui::is_gpu_degraded`. Unsupported
fallback requests fail explicitly with
`UnsupportedCapability("gpu_degradation_fallback")`.

The Mock backend defaults to all capabilities for backwards-compatible tests
and deterministic simulation. Set a Mock profile with
`MockBackend::set_gpu_surface_capabilities`; both placeholder and 2D fallback
states are recorded, and the 2D path accepts `Ui::set_canvas_scene`. GTK4 and
Win32 report their existing native Vulkan host-handle support. Cocoa reports
no GPU surfaces and returns the typed Vulkan capability error rather than
`UnsupportedWidget`. No native backend advertises diagnostic placeholder or
2D fallback rendering yet; `CAMetalLayer` and standardized
`raw-window-handle` support remain future work. See the [CAP-026 decision
record](https://github.com/chrisliebert/the-native-contract/blob/main/native-gui-docs/decisions/cap-026-gpu-surface-contract.md) and
[claim ledger](../quality/claim-evidence-ledger.md#ledger).

## `RichText` styled-text widget (MD-003, epic B-792)

Design source: [MarkPad PRD](../prds/prd-markdown-editor.md) §7. Status: **delivered** (Mock + GTK4 + Win32 + Cocoa; B-795–B-798, B-800).

- **Kind:** `WidgetKind::RichText` — an editable multi-line text control whose text is plain UTF-8 and whose presentation is a list of `TextRun { range, style }` byte ranges with a `TextStyle` (bold, italic, underline, strikethrough, monospace, scale, foreground/background, dimmed, indent, link).
- **Contract:** `Ui::set_rich_text_runs` never mutates text, caret, or selection (offset-stable restyling); runs layer in order; ranges must fall on UTF-8 boundaries and backends convert to native units. `UiEvent::TextChanged` and selection events match `TextArea`.
- **Native mapping:** GTK4 `GtkTextView` + `GtkTextTag`; Win32 RichEdit 4.1 `CHARFORMAT2W`/`PARAFORMAT2`; Cocoa `NSTextView` + `NSTextStorage` attributes; Mock stores runs for assertions.
- **Rows:** MD-003a Mock + API (B-795), MD-003b GTK (B-796), MD-003c Win32 (B-797), MD-003d Cocoa (B-798), inline images MD-005 (B-800).
