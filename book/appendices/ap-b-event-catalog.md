# Appendix B — The UiEvent Catalog

Every variant of `UiEvent` in the `Native GUI` runtime model, detailing payload structures,
producing widgets, native platform substrate sources, and lifecycle invariants.

Ordering contracts, dispatch pipelines, and handler patterns are introduced in
Chapter 9 (*The Event Loop and Event Handling*); asynchronous task events and the
thread proxy are examined in Chapter 15 (*Background Work and Threads*).

> **Internal Marker Variant.** The variant `TasksPending` is an internal engine wake
> sentinel posted to the message pump. It is intercepted and consumed directly by
> `Ui` during queue draining and is **never delivered to application code**.

---

## Portable foundation events (Mock-only extensions)

The following events ship in the shared model, including no-default builds.
Their new window/MIME/timer producers are currently Mock-only; native support
remains B-1046/B-1047/B-1049. Legacy row and OS-file drags are separate.

| Variant | Payload | Contract |
|---|---|---|
| `PopupDismissed` | `widget_id`, `PopupDismissReason` | Once per active popup session on user/system dismissal; programmatic hide/remove is silent |
| `DragSessionStarted` | `widget_id`, `DragSessionId`, `kinds` | One active text/custom-MIME session |
| `DragEntered` | `target`, `session`, `position`, `offered` | Compatible target; MIME offers normalized |
| `DragMoved` | `target`, `session`, `position` | Motion over the current target |
| `DragExited` | `target`, `session` | Leaves the current target before a terminal outcome |
| `DragDropped` | `target`, `session`, `position`, `DragPayload`, `DropEffect` | Exactly one terminal payload delivery |
| `DragCancelled` | `session`, `DropCancelReason` | Exactly one terminal cancellation instead of a drop |
| `TimerFired` | `TimerId`, `elapsed: Duration`, `missed: u32` | At-least deadline; elapsed from start, missed counts additional skipped deadlines |
| `MotionTicked` | `MotionId`, `widget_id`, `progress: f32` | Coalesced linear progress at 16 ms cadence, capped at 1.0; cancellation/removal purges pending events |
| `MotionFinished` | `MotionId`, `widget_id` | Exactly once after terminal progress; both motion events route to the widget; hiding preserves motion |

Motion events ship with the Mock producer (B-1050); native motion still
refuses with `ui_motion`. Bounded RGBA resource storage ships on Mock
(B-1048), but drag previews and animated-image events remain proposals
(B-1047/B-1051).

## 1. The Dispatch and Processing Pipeline

Every event dequeued by the event loop passes through the three-phase pipeline
inside `Ui::dispatch_event` (and the `pre_dispatch` hook) before reaching application
handlers:

```
[ Native OS Message Pump / Mock Event Queue ]
                     │
                     ▼
┌─────────────────────────────────────────────────────────┐
│ Phase 1: Pre-Dispatch Invariants & State Synchronization│
│  - Drain asynchronous task commands from UiProxy        │
│  - Recompute layout tree if layout root was invalidated │
│  - Mirror toggle/selection state (e.g. remember picker) │
│  - Track keyboard focus target across widgets           │
└────────────────────────────┬────────────────────────────┘
                             │
                             ▼
┌─────────────────────────────────────────────────────────┐
│ Phase 2: Widget-Registered Direct Callbacks             │
│  - Execute closures registered via ui.on_click(), etc.  │
│  - Handlers execute with immediate immutable spec view  │
└────────────────────────────┬────────────────────────────┘
                             │
                             ▼
┌─────────────────────────────────────────────────────────┐
│ Phase 3: Application Event Handler or Message Route     │
│  - Handlers passed to Ui::run_until_closed_with(&mut Ui)│
│  - Or translated via Routes<M> to typed app messages   │
└─────────────────────────────────────────────────────────┘
```

### Ordering Contracts

1. **Text Keystrokes:** Key events strictly follow `KeyDown` → `Char` (committed text) → `KeyUp`.
2. **Accelerators:** Keystrokes claimed by a menu accelerator emit `MenuItemSelected` instead of
   `KeyDown` or `Char`. However, the trailing `KeyUp` is **still delivered** so applications can
   reliably clear modifier and key-hold state.
3. **IME Preedit & Commits:** Preedit strings arrive in `CompositionChanged(Some(...))`.
   When committed, `Char` carries the text and `CompositionChanged(None)` signals end-of-composition.
   Because platform ordering varies (Win32 commits before clearing preedit; GTK clears preedit first),
   applications must treat both signals independently without assuming relative arrival order.
4. **Picker Previews:** Pickers emitting live candidate changes (`ColorChanged`, `FontChanged`)
   guarantee that an eventual cancellation emits `ColorSelected(None)` or `FontSelected(None)`.
   Applications rendering live previews must restore their prior state upon receiving a `None` result.

---

## 2. Interaction and Value Events

These events signal primary user interactions with interactive controls.

### `Clicked`
```rust
UiEvent::Clicked {
    widget_id: WidgetId,
}
```
- **Produced By:** `Button`, `Image` (single click; PG-101), tray-icon service (CAP-006),
  and synthesized programmatically by `Ui::activate` (Mock emits `Clicked` on activate).
  (Native `LinkLabel` emits `LinkActivated`; native dialogs emit their own response variants).
- **Native Origin:**
  - **Win32:** `WM_COMMAND` with notification code `BN_CLICKED` or `STN_CLICKED` on subclassed controls.
  - **GTK4:** `gtk::Button::connect_clicked` signal; `gtk::GestureClick` on custom widgets.
  - **Cocoa:** Target-action callback from `NSButton`, `NSClickGestureRecognizer` on `NSImageView`.
  - **Mock:** `MockBackend::click`, `MockBackend::activate`.
- **Handling Example:**
  ```rust
  UiEvent::Clicked { widget_id } if widget_id == submit_btn => {
      ui.set_enabled(submit_btn, false)?;
      start_processing(&mut ui)?;
  }
  ```

### `Toggled`
```rust
UiEvent::Toggled {
    widget_id: WidgetId,
    checked: bool,
}
```
- **Produced By:** `Checkbox`, `RadioButton`.
- **Native Origin:**
  - **Win32:** `WM_COMMAND` with `BN_CLICKED`, reading `BM_GETCHECK`.
  - **GTK4:** `gtk::CheckButton::connect_toggled` signal.
  - **Cocoa:** Target-action selector inspecting `NSButton.state`.
  - **Mock:** `MockBackend::toggle`, `MockBackend::set_checked`.
- **Invariants:** Programmatic `Ui::set_checked` does **not** emit `Toggled` (programmatic-echo suppression).

### `TextChanged`
```rust
UiEvent::TextChanged {
    widget_id: WidgetId,
    text: String,
}
```
- **Produced By:** `TextInput`, `TextArea`, `RichText`. Emitted per individual keystroke or paste edit.
- **Native Origin:**
  - **Win32:** `WM_COMMAND` with `EN_CHANGE` on `EDIT` controls.
  - **GTK4:** `gtk::Editable::connect_changed` on `Entry`, `GtkTextBuffer::connect_changed` on `TextView`.
  - **Cocoa:** `NSControlTextDidChangeNotification` via delegate.
  - **Mock:** `MockBackend::set_text` when user-simulated.

### `TextSubmitted`
```rust
UiEvent::TextSubmitted {
    widget_id: WidgetId,
    text: String,
}
```
- **Produced By:** `TextInput` (single-line text field when user presses Enter/Return).
- **Native Origin:**
  - **Win32:** Subclassed `WM_CHAR` / `WM_KEYDOWN` intercepting `VK_RETURN` (without `ES_WANTRETURN`).
  - **GTK4:** `gtk::Entry::connect_activate` signal.
  - **Cocoa:** `NSControlTextEditingDelegate` selector `control:textView:doCommandBySelector:` with `insertNewline:`.
  - **Mock:** `MockBackend::submit_text`.

### `SuggestionSelected` & `SuggestionDismissed`
```rust
UiEvent::SuggestionSelected {
    widget_id: WidgetId,
    text: String,
}

UiEvent::SuggestionDismissed {
    widget_id: WidgetId,
}
```
- **Produced By:** `TextInput` with completion items installed (`INPUT-001`).
- **Semantics:** `SuggestionSelected` occurs when the user confirms a dropdown suggestion item with Enter or
  click. The app applies the selected text via `Ui::set_text`. If the popup closes without a choice (Escape,
  click away, blur), `SuggestionDismissed` is emitted instead. Exactly one of the two events concludes a popup session.

### `ValueChanged`
```rust
UiEvent::ValueChanged {
    widget_id: WidgetId,
    value: i32,
}
```
- **Produced By:** `Slider`, `SpinBox`.
- **Native Origin:**
  - **Win32:** `WM_HSCROLL` / `WM_VSCROLL` for Trackbar (`TBM_SETPOS`); `WM_NOTIFY` with `UDN_DELTAPOS` on UpDown.
  - **GTK4:** `gtk::Range::connect_value_changed` / `gtk::SpinButton::connect_value_changed`.
  - **Cocoa:** Target-action from `NSSlider` and `NSStepper`.
  - **Mock:** `MockBackend::set_value`.

### `DateChanged`
```rust
UiEvent::DateChanged {
    widget_id: WidgetId,
    iso_date: String, // Format: YYYY-MM-DD
}
```
- **Produced By:** `DatePicker`.
- **Payload:** Strictly validated ISO 8601 calendar date (`YYYY-MM-DD`).
- **Native Origin:**
  - **Win32:** `WM_NOTIFY` with `DTN_DATETIMECHANGE` from `SysDateTimePick32`.
  - **GTK4:** `gtk::Calendar` day-selected signal.
  - **Cocoa:** `NSDatePicker` target-action selector.

### `CalendarDateSelected` & `CalendarMonthChanged`
```rust
UiEvent::CalendarDateSelected {
    widget_id: WidgetId,
    date: CalendarDate,
    selected_dates: Vec<CalendarDate>,
}

UiEvent::CalendarMonthChanged {
    widget_id: WidgetId,
    year: i32,
    month: u32,
}
```
- **Produced By:** `Calendar` widget (CAP-024).
- **Semantics:** `CalendarDateSelected` reports the selected date and the complete selection set for single or multi-date calendars. `CalendarMonthChanged` signals month navigation via calendar navigation buttons.

### `LinkActivated`
```rust
UiEvent::LinkActivated {
    widget_id: WidgetId,
    url: String,
}
```
- **Produced By:** `LinkLabel`.
- **Semantics:** User activated a hyperlink button. Default handlers open the system browser via platform URL hooks.

### `ProgressChanged`
```rust
UiEvent::ProgressChanged {
    widget_id: WidgetId,
    value: f64,
}
```
- **Produced By:** `ProgressBar` (reserved vocabulary; no native backend emitter yet). Emitted when progress transitions (range `0.0` to `1.0`).

---

## 3. Selection and DataGrid Events

Events for list structures, hierarchical trees, and virtualized tabular grids.

### `SelectionChanged`
```rust
UiEvent::SelectionChanged {
    widget_id: WidgetId,
    selected: Option<String>,
    index: Option<usize>,
}
```
- **Produced By:** `ListView`, `DataList`, `TreeView`, `Tabs`, `ComboBox`, `FileChooserDialog`.
- **Guideline:** **Always match on `index`** rather than `selected` text. Text labels can collide, be localized,
  or be dynamically reformatted, while `index` represents the stable model row or tab position.

### `MultiSelectionChanged`
```rust
UiEvent::MultiSelectionChanged {
    widget_id: WidgetId,
    indices: Vec<usize>,
}
```
- **Produced By:** Multi-select enabled `ListView`, `DataList`, and `TreeView`.
- **Payload:** Sorted vector of zero-based selected indices.

### `Activated`
```rust
UiEvent::Activated {
    widget_id: WidgetId,
    index: Option<usize>,
}
```
- **Produced By:** Row lists (`ListView`, `DataList`), `DataGrid` lines, and `Image` widgets.
- **Trigger:** Double-clicking a row/cell or pressing Enter on an item with focus.

### `GridCellClicked` & `GridSelectionChanged`
```rust
UiEvent::GridCellClicked {
    widget_id: WidgetId,
    row: usize,
    col: usize,
}

UiEvent::GridSelectionChanged {
    widget_id: WidgetId,
    selected_ranges: Vec<(usize, usize)>,
}
```
- **Produced By:** `DataGrid`. `GridCellClicked` provides point selection; `GridSelectionChanged` provides
  bounding box coordinates for 2D cell selections.

### `GridCellEditingStarted` & `GridCellEditingFinished`
```rust
UiEvent::GridCellEditingStarted {
    widget_id: WidgetId,
    row: usize,
    col: usize,
}

UiEvent::GridCellEditingFinished {
    widget_id: WidgetId,
    row: usize,
    col: usize,
    new_value: String,
}
```
- **Produced By:** `DataGrid` with editable column delegates installed.
- **Invariants:** `GridCellEditingFinished` is emitted when the user presses Enter or tabs away. If editing is
  cancelled via Escape, `GridCellEditingFinished` is **not** emitted, and the grid discards the in-flight draft.

---

## 4. Toolbar Events

Native toolbars (`WidgetKind::Toolbar`, `NPC-007`) emit specialized events identifying actions by `ToolId`.

### `ToolActivated`
```rust
UiEvent::ToolActivated {
    widget_id: WidgetId,
    tool_id: ToolId,
}
```
- **Produced By:** Plain (push-button) tools. Disabled or hidden tools consume clicks without emitting events.

### `ToolToggled`
```rust
UiEvent::ToolToggled {
    widget_id: WidgetId,
    tool_id: ToolId,
    checked: bool,
}
```
- **Produced By:** Checkable or radio tools.
- **Radio Exclusivity Invariant:** When switching tools in a radio group, two events arrive in toolbar sequence:
  first `ToolToggled { tool_id: old_id, checked: false }`, then `ToolToggled { tool_id: new_id, checked: true }`.
  Programmatic calls to `Ui::set_tool_state` do **not** echo this event.

### `ToolDropdown`
```rust
UiEvent::ToolDropdown {
    widget_id: WidgetId,
    tool_id: ToolId,
}
```
- **Produced By:** Dropdown tools when the chevron or tool face is activated. The application is expected to
  anchor and open a context menu using `Ui::attach_context_menu`.

### `ToolHovered` & `ToolContext`
```rust
UiEvent::ToolHovered {
    widget_id: WidgetId,
    tool_id: Option<ToolId>,
}

UiEvent::ToolContext {
    widget_id: WidgetId,
    tool_id: ToolId,
}
```
- **Semantics:** `ToolHovered` signals pointer enter (`Some(ToolId)`) or pointer exit (`None`) for hot-tracking
  and status bar hints. `ToolContext` signals a secondary right-click on the tool.

---

## 5. Menus, Dialogs, and Window Lifecycle

### `MenuItemSelected`
```rust
UiEvent::MenuItemSelected {
    menu_id: MenuId,
    item_id: MenuItemId,
}
```
- **Produced By:** Window menu bar items, context popup menus, and keyboard accelerators.
- **Handling Example:**
  ```rust
  UiEvent::MenuItemSelected { item_id, .. } => match item_id {
      ID_FILE_OPEN => show_open_dialog(&mut ui)?,
      ID_FILE_SAVE => save_current_file(&mut ui)?,
      ID_APP_EXIT  => ui.close_window(main_window)?,
      _ => {}
  }
  ```

### `DialogResponse`
```rust
UiEvent::DialogResponse {
    token: u64,
    confirmed: bool,
}
```
- **Produced By:** Asynchronous response from programmatic confirm dialogs (`Ui::show_confirm_dialog`).
  The `token` correlates with the return value of `show_confirm_dialog`.

### `FileDialogResponse`
```rust
UiEvent::FileDialogResponse {
    token: u64,
    paths: Vec<std::path::PathBuf>,
}
```
- **Produced By:** Asynchronous response from function-style file dialogs (`Ui::show_file_dialog`).
  The `token` correlates with the return value of `show_file_dialog`. An empty `paths` vector indicates
  the user cancelled the dialog.
- **Handling Example:**
  ```rust
  UiEvent::FileDialogResponse { token, paths } => {
      if let Some(path) = paths.first() {
          load_document(&mut ui, path)?;
      }
  }
  ```

### `WindowResized`
```rust
UiEvent::WindowResized {
    widget_id: WidgetId,
    width: i32,
    height: i32,
}
```
- **Produced By:** Top-level windows. Automatically triggers owned layout recomputations when a layout root
  is registered on the window via `Ui::set_layout_root`.

### `SplitPaneMoved`
```rust
UiEvent::SplitPaneMoved {
    widget_id: WidgetId,
    position: i32,
    extent: i32,
}
```
- **Produced By:** Win32, GTK4 (`GtkPaned`), macOS Cocoa (`NSSplitView` via `NSSplitViewDelegate`), and Mock backend split-pane containers (`WidgetKind::SplitPane`) when the divider position changes or the container is resized (`B-1318`). `position` is the first pane's extent along the split axis; `extent` is the total container extent along that axis.

### `CloseRequested`
```rust
UiEvent::CloseRequested {
    widget_id: WidgetId,
}
```
- **Produced By:** Windows with close-guard protection enabled (`Ui::set_close_guard(window, true)`).
- **Semantics:** The native window manager close button or shortcut was activated. The window **remains open**
  until the application explicitly invokes `Ui::close_window(widget_id)` (e.g. after verifying unsaved changes).

### `WindowClosed`
```rust
UiEvent::WindowClosed {
    widget_id: WidgetId,
}
```
- **Produced By:** Windows after native teardown has completed. The runner loop terminates when all windows close.

---

## 6. Native Picker Dialogs

Strongly typed dialogs for color and font selection (`NPC-003`, `NPC-005`).

### `ColorChanged` & `ColorSelected`
```rust
UiEvent::ColorChanged {
    widget_id: WidgetId,
    color: Rgba,
}

UiEvent::ColorSelected {
    widget_id: WidgetId,
    color: Option<Rgba>,
}
```
- **Produced By:** `WidgetKind::ColorDialog`.
- **Preview Rollback Contract:** `ColorChanged` represents live hover/candidate previews while the dialog is open.
  `ColorSelected` is the terminal event: `Some(Rgba)` if accepted, or `None` if cancelled. An app applying live
  previews must revert to its original color if `ColorSelected` receives `None`.

### `FontChanged`, `FontSelected` & `HelpRequested`
```rust
UiEvent::FontChanged {
    widget_id: WidgetId,
    descriptor: FontDescriptor,
}

UiEvent::FontSelected {
    widget_id: WidgetId,
    selection: Option<(FontDescriptor, FontEffects)>,
}

UiEvent::HelpRequested {
    widget_id: WidgetId,
}
```
- **Produced By:** `WidgetKind::FontDialog`.
- **Semantics:** Mirrors the color picker contract. `selection` in `FontSelected` carries the chosen font
  descriptor and effects (underline, strikeout, color) or `None` if cancelled. `HelpRequested` indicates the
  user clicked the dialog's Help affordance on platforms supporting it.

---

## 7. Drag and Drop Events

In-process row reordering and OS-level file drops.

### `DragStarted` & `Dropped`
```rust
UiEvent::DragStarted {
    widget_id: WidgetId,
    indices: Vec<usize>,
}

UiEvent::Dropped {
    widget_id: WidgetId,
    target_index: usize,
    source_indices: Vec<usize>,
}
```
- **Produced By:** Drag-and-drop enabled collection widgets (`ListView`, `DataList`).
- **Semantics:** Enables internal reordering without custom OS clipboard serialization.

### `FilesDropped`
```rust
UiEvent::FilesDropped {
    widget_id: WidgetId,
    paths: Vec<String>,
}
```
- **Produced By:** Windows or widgets configured via `Ui::set_file_drop_target`.
- **Native Origin:**
  - **Win32:** `WM_DROPFILES` (`HDROP` shell API).
  - **GTK4:** `GtkDropTarget` configured for `G_TYPE_FILE`.
  - **Cocoa:** `NSDraggingDestination` accepting `NSPasteboardTypeFileURL`.

### `UrlsDropped` & `TextDropped`
```rust
UiEvent::UrlsDropped {
    widget_id: WidgetId,
    urls: Vec<String>,
    offset: Option<usize>,
}

UiEvent::TextDropped {
    widget_id: WidgetId,
    text: String,
    offset: Option<usize>,
}
```
- **Produced By:** Windows or widgets configured to receive dropped URLs or plain text (MD-004).
- **Semantics:** Delivered when web links, browser URLs, or external text snippets are dragged and dropped onto a registered drop target. `offset` specifies insertion point index when provided by the backend.

---

## 8. Pointer and Canvas Input

Delivered directly for custom-drawn `Canvas` controls (`B-057`, `B-058`).

```rust
UiEvent::PointerDown {
    widget_id: WidgetId,
    x: f32,
    y: f32,
    button: u8, // 1 = Left, 2 = Middle, 3 = Right
}

UiEvent::PointerMove {
    widget_id: WidgetId,
    x: f32,
    y: f32,
}

UiEvent::PointerUp {
    widget_id: WidgetId,
    x: f32,
    y: f32,
    button: u8,
}
```
- **Coordinates:** `x` and `y` reach application code as widget-local logical
  pixels at the 96-DPI baseline, relative to the Canvas origin `(0.0, 0.0)`.
  `Ui` divides backend-provided coordinates by
  `max(Backend::widget_scale_factor(widget_id), 1.0)` once before returning each
  pointer event. The backend method defaults to `1.0`; factors below `1.0` are
  identity. `Ui::logical_pointer_projection` is for raw positions outside the
  event stream, not for already-normalized events. Native-lane conformance and
  host-gated evidence remain tracked by B-1020.

---

## 9. Keyboard and Text Input

Hardware keystrokes and internationalized input method (IME) composition.

### `KeyDown` & `KeyUp`
```rust
UiEvent::KeyDown {
    widget_id: WidgetId,
    key: String,
    ctrl: bool,
    shift: bool,
    alt: bool,
}

UiEvent::KeyUp {
    widget_id: WidgetId,
    key: String,
    ctrl: bool,
    shift: bool,
    alt: bool,
}
```
- **Text-Editing Exception:** When focus is held by an active text entry (`TextInput`, `TextArea`), standard
  clipboard keys (Ctrl+C/V/X), undo/redo (Ctrl+Z/Y), Delete, and Backspace are processed directly by the control
  and never intercepted by application-level menu accelerators.

### `Char` & `CompositionChanged`
```rust
UiEvent::Char {
    widget_id: WidgetId,
    text: String,
}

UiEvent::CompositionChanged {
    widget_id: WidgetId,
    text: Option<String>,
}
```
- **Semantics:** `Char` delivers layout-committed text (including multi-byte Unicode scalars).
  `CompositionChanged(Some(preedit))` delivers uncommitted candidate text during IME composition.
  `CompositionChanged(None)` signals composition termination.

---

## 10. Focus, Theme, Displays, and Async Tasks

### `FocusChanged`
```rust
UiEvent::FocusChanged {
    widget_id: WidgetId,
    focused: bool,
}
```
- **Produced By:** Focusable controls upon focus gain (`true`) or loss (`false`).

### `ThemeChanged`
```rust
UiEvent::ThemeChanged {
    mode: ThemeMode,
    high_contrast: bool,
}
```
- **Produced By:** Backends with OS theme monitoring. Informs the application that the system switched
  between light and dark modes or high-contrast settings.

### `DisplayChanged`
```rust
#[cfg(feature = "displays")]
UiEvent::DisplayChanged {
    display: DisplayInfo,
}
```
- **Produced By:** Window migration across monitors with distinct scale factors or resolution transitions. Feature-gated by `displays`.

### `TasksPending` & `Task`
```rust
UiEvent::TasksPending // Internal sentinel

#[cfg(feature = "async")]
UiEvent::Task(TaskEvent) // Asynchronous background task notification
```
- **`TasksPending`:** Private engine wake hook. Consumed during event draining; never exposed to user code.
- **`Task`:** Feature-gated by `async`. Carries `Progress { task, value }`, `Finished { task }`, `Failed { task, message }`,
  or `Aborted { widget_id, command, reason }` (`crates/native-gui-core/src/async_ui.rs`) posted by worker threads through `UiProxy`.

---

## 11. Complete Summary Reference Table

| Variant | Payload Fields | Primary Widget Sources | Native Origin Mechanism |
|---|---|---|---|
| `Clicked` | `widget_id` | Button, LinkLabel, Image, Dialogs, tray icon service | Win32 `BN_CLICKED`, GTK `clicked`, Cocoa action |
| `Toggled` | `widget_id`, `checked` | Checkbox, RadioButton | Win32 `BM_GETCHECK`, GTK `toggled`, Cocoa action |
| `TextChanged` | `widget_id`, `text` | TextInput, TextArea | Win32 `EN_CHANGE`, GTK `changed`, Cocoa `textDidChange` |
| `TextSubmitted` | `widget_id`, `text` | TextInput | Win32 `VK_RETURN`, GTK `activate`, Cocoa newline command |
| `SuggestionSelected` | `widget_id`, `text` | TextInput | Completion popup accept (click or Enter) |
| `SuggestionDismissed` | `widget_id` | TextInput | Completion popup dismissal (Escape or blur) |
| `ValueChanged` | `widget_id`, `value` | Slider, SpinBox | Win32 `TBM_SETPOS` / `UDN_DELTAPOS`, GTK `value-changed` |
| `DateChanged` | `widget_id`, `iso_date` | DatePicker | Win32 `DTN_DATETIMECHANGE`, GTK `day-selected` |
| `LinkActivated` | `widget_id`, `url` | LinkLabel | Win32 link click, GTK `activate-link` |
| `ProgressChanged` | `widget_id`, `value` | ProgressBar | Range update notification |
| `SelectionChanged` | `widget_id`, `selected`, `index` | Lists, Trees, Tabs, Combos | Win32 `LBN_SELCHANGE`, GTK `changed`, Cocoa table selection |
| `MultiSelectionChanged` | `widget_id`, `indices` | Multi-select Lists & Trees | Win32 multi-select query, GTK selection model |
| `Activated` | `widget_id`, `index` | Lists, DataGrid, Image | Double-click or Return activation |
| `GridCellClicked` | `widget_id`, `row`, `col` | DataGrid | Cell pointer hit |
| `GridSelectionChanged` | `widget_id`, `selected_ranges` | DataGrid | Range box selection update |
| `GridCellEditingStarted`| `widget_id`, `row`, `col` | DataGrid | Inline editor spawned |
| `GridCellEditingFinished`| `widget_id`, `row`, `col`, `new_value`| DataGrid | Inline edit committed (Enter/Tab) |
| `ToolActivated` | `widget_id`, `tool_id` | Toolbar | Plain tool button activation |
| `ToolToggled` | `widget_id`, `tool_id`, `checked` | Toolbar | Checkable/radio tool toggle |
| `ToolDropdown` | `widget_id`, `tool_id` | Toolbar | Dropdown chevron activation |
| `ToolHovered` | `widget_id`, `tool_id` | Toolbar | Hot-item tracking enter/leave |
| `ToolContext` | `widget_id`, `tool_id` | Toolbar | Tool secondary right-click |
| `MenuItemSelected` | `menu_id`, `item_id` | Menus, Accelerators | Win32 `WM_COMMAND`, GTK `GAction`, Cocoa `NSMenuItem` action |
| `DialogResponse` | `token`, `confirmed` | Window / App | `Ui::show_confirm_dialog` response |
| `FileDialogResponse` | `token`, `paths` | Window / App | `Ui::show_file_dialog` response |
| `WindowResized` | `widget_id`, `width`, `height` | Window | Win32 `WM_SIZE`, GTK `resize`, Cocoa `windowDidResize` |
| `SplitPaneMoved` | `widget_id`, `position`, `extent` | SplitPane | Native split-pane divider move or allocation update |
| `CloseRequested` | `widget_id` | Window (Close Guard) | Win32 `WM_CLOSE`, GTK `close-request`, Cocoa window should close |
| `WindowClosed` | `widget_id` | Window | Win32 `WM_DESTROY`, GTK window destroy |
| `ColorChanged` | `widget_id`, `color` | ColorDialog | Color chooser live preview hover |
| `ColorSelected` | `widget_id`, `color` | ColorDialog | Color chooser final selection or cancel |
| `FontChanged` | `widget_id`, `descriptor` | FontDialog | Font chooser live preview hover |
| `FontSelected` | `widget_id`, `selection` | FontDialog | Font chooser final selection or cancel |
| `HelpRequested` | `widget_id` | FontDialog, ColorDialog | Dialog help button click |
| `DragStarted` | `widget_id`, `indices` | Draggable Lists | Item drag threshold crossed |
| `Dropped` | `widget_id`, `target_index`, `source_indices` | Drop Targets | Reorder drop completed |
| `FilesDropped` | `widget_id`, `paths` | Window, File Drop Targets| Win32 `WM_DROPFILES`, GTK drop, Cocoa file URL drop |
| `PointerDown` | `widget_id`, `x`, `y`, `button` | Canvas | Press; `x`/`y` are widget-local logical pixels (96-DPI) |
| `PointerMove` | `widget_id`, `x`, `y` | Canvas | Motion; `x`/`y` are widget-local logical pixels (96-DPI) |
| `PointerUp` | `widget_id`, `x`, `y`, `button` | Canvas | Release; `x`/`y` are widget-local logical pixels (96-DPI) |
| `KeyDown` | `widget_id`, `key`, modifiers | Focused Widget | Win32 `WM_KEYDOWN`, GTK `key-pressed`, Cocoa key down |
| `KeyUp` | `widget_id`, `key`, modifiers | Focused Widget | Win32 `WM_KEYUP`, GTK `key-released`, Cocoa key up |
| `Char` | `widget_id`, `text` | Focused Widget | Win32 `WM_CHAR`, GTK insert text, Cocoa insertText |
| `CompositionChanged` | `widget_id`, `text` | Focused Widget | Win32 `WM_IME_COMPOSITION`, GTK preedit, Cocoa marked text |
| `FocusChanged` | `widget_id`, `focused` | Focusable Widget | Win32 `WM_SETFOCUS`/`KILLFOCUS`, GTK focus, Cocoa responder |
| `ThemeChanged` | `mode`, `high_contrast` | System Environment | OS light/dark mode switch |
| `DisplayChanged` | `display` | Window Environment | Win32 `WM_DPICHANGED`, GTK surface change, Cocoa screen change |
| `TasksPending` | *none* | Engine Internal | Thread wake hook pipe marker (filtered from app) |
| `Task` | `TaskEvent` enum | Worker Threads | `UiProxy` background task notifications |
| `UrlsDropped` | `widget_id`, `urls`, `offset` | Window, Drop Targets | Dropped URLs from external browser or web drag |
| `TextDropped` | `widget_id`, `text`, `offset` | Window, Drop Targets | Dropped plain text from external selection drag |
| `CalendarDateSelected` | `widget_id`, `date`, `selected_dates` | Calendar | Date selection commit in calendar month view |
| `CalendarMonthChanged` | `widget_id`, `year`, `month` | Calendar | Calendar month navigation transition |
| `PopupDismissed` | `widget_id`, `reason` | Popup, Suggestions | Popup session dismissed by user or system action |
| `DragSessionStarted` | `widget_id`, `session`, `kinds` | Drag Sources | Drag session initiated on configured source widget |
| `DragEntered` | `target`, `session`, `position`, `offered` | Drop Targets | Drag pointer crossed into compatible target |
| `DragMoved` | `target`, `session`, `position` | Drop Targets | Drag motion over active drop target |
| `DragExited` | `target`, `session` | Drop Targets | Drag pointer left target without dropping |
| `DragDropped` | `target`, `session`, `position`, `payload`, `effect` | Drop Targets | Terminal drop accepted and payload delivered |
| `DragCancelled` | `session`, `reason` | Drag Sources/Targets | Drag session terminated without payload delivery |
| `TimerFired` | `timer`, `elapsed`, `missed` | Timers | Timer deadline serviced on UI event loop |
| `MotionTicked` | `motion`, `widget_id`, `progress` | Motions | Coalesced animation progress tick |
| `MotionFinished` | `motion`, `widget_id` | Motions | Animation completed terminal progress |

---

*Sources:* `crates/native-gui-core/src/events.rs`, `crates/native-gui-core/src/ui.rs`, `crates/native-gui-core/src/async_ui.rs`, `crates/native-gui-core/src/windowing.rs`, `crates/native-gui-core/src/drag.rs`, `crates/native-gui-core/src/timer.rs`, `docs/reference/widget-reference.md`.  
**See also:** Chapter 9 (*The Event Loop and Event Handling*), Chapter 15 (*Background Work and Threads*).
