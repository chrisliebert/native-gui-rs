# Widget Reference

Choose a native control, see what it looks like, and find the options and events
you need. This reference covers all 34 shared `WidgetKind` variants in `native-gui` (verified against `ALL_KINDS` in `crates/native-gui-core/src/widgets.rs`), from a push button to a retained drawing surface, plus the opt-in `PropertyGrid`, `StyledText`, and `WebView` widgets built on top of them: 37 widgets in all.

**Start here:** [Choose a widget](#category-index) ·
[Native appearance](#one-api-native-appearance) ·
[Composition](#compose-a-widget-tree) ·
[Shared APIs](#shared-option-model) ·
[Layout Node Field Mapping](#layout-node-field-mapping-native-gui--layout-engine--wxsizer-equivalent) ·
[Widget details](#widget-details) ·
[Run an example](#try-a-widget)

> **Reading the previews.** Images are existing repository captures, not mockups.
> Every preview is a five-column table (Windows Win32, Linux GTK4, macOS
> Cocoa, Web WASM, and TUI Cell Grid), with an explicit note where a lane cannot render the widget. Click an
> image to inspect it at full resolution. A screenshot demonstrates appearance at capture time, not
> every interaction or feature. The generated
> [Screenshot Gallery](../screenshot-gallery.md#core-widget-matrix) remains the
> complete five-lane inventory; the [Testing Matrix](../quality/testing-matrix.md)
> owns support status.

## Category index

Start with the job your interface needs to do. Each link leads to the widget's
purpose, metadata, setter APIs, events, example source, a short code example,
and a five-platform native preview where captures exist.

| You want to… | Choose from |
|---|---|
| Structure a window | [Window](#window), [Container](#container), [GroupBox](#groupbox), [Tabs](#tabs), [SplitPane](#splitpane), [Separator](#separator) |
| Show text or trigger a command | [Label](#label), [Button](#button), [LinkLabel](#linklabel), [Toolbar](#toolbar) |
| Edit text | [TextInput](#textinput) for one line; [TextArea](#textarea) for a document; [RichText](#richtext) for styled documents with inline formatting and images; [StyledText](#styledtext) for code and logs with syntax styling (`styled-text` feature) |
| Make a choice | [Checkbox](#checkbox) for a boolean, [RadioButton](#radiobutton) for grouped options, [ComboBox](#combobox) for a single drop-down, [MultiSelect](#multiselect) for multiple selections |
| Set a number or date | [Slider](#slider), [SpinBox](#spinbox), [DatePicker](#datepicker), [Calendar](#calendar) |
| Report task progress | [ProgressBar](#progressbar) |
| Inspect and edit an object's properties | [PropertyGrid](#propertygrid) (composite of native editors, `property-grid` feature) |
| Browse records | [DataList](#datalist) for simple rows, [ListView](#listview) for optional columns, [TreeView](#treeview) for hierarchy, [DataGrid](#datagrid) for cell-oriented tables |
| Display or draw media | [Image](#image), [Canvas](#canvas), [VulkanCanvas](#vulkancanvas), [MetalCanvas](#metalcanvas) (GPU/lane-dependent) |
| Show web content or a web-based UI | [WebView](#webview) (the system browser engine, `webview` feature) |
| Ask for a file or show an alert | [FileChooserDialog](#filechooserdialog), [AlertDialog](#alertdialog) |
| Model a color or font picker | [ColorDialog](#colordialog), [FontDialog](#fontdialog) (Native platform dialogs on Win32, GTK4, and Cocoa; Mock headless contract) |
| System notification area / daemon | [System Tray & Status Icons](#system-tray-and-status-icons) (owned by `Ui`) |

**Often confused:** `Container` organizes children; `GroupBox` adds a titled
frame. `Tabs` switches pages; `SplitPane` keeps two panes visible. `Image`
displays a source; `Canvas` paints an application-owned scene or raster layer.

## One API, native appearance

The same `WidgetKind::Button` and `UiEvent::Clicked` contract produces a control
with the host platform's styling. Native appearance is not pixel-identical
appearance: window decorations, spacing, fonts, and control geometry can differ.

| Windows · Win32 | Linux · GTK4 | macOS · Cocoa | Web · WASM | TUI · Cell Grid |
|---|---|---|---|---|
| [<img src="../screenshots/windows/widgets/gui_widget_button.png" alt="Win32 window with a native Press button" width="180">](../screenshots/windows/widgets/gui_widget_button.png) | [<img src="../screenshots/linux/widgets/gui_widget_button.png" alt="GTK4 window with a native Press button" width="180">](../screenshots/linux/widgets/gui_widget_button.png) | [<img src="../screenshots/macos/widgets/gui_widget_button.png" alt="Cocoa window with a native Press button" width="180">](../screenshots/macos/widgets/gui_widget_button.png) | [<img src="../screenshots/web/widgets/gui_widget_button.png" alt="Web gui_widget_button example" width="180">](../screenshots/web/widgets/gui_widget_button.png) | [<img src="../screenshots/tui/widgets/gui_widget_button.png" alt="TUI gui_widget_button example" width="180">](../screenshots/tui/widgets/gui_widget_button.png) |

*Figure 1: The same button example on Windows Win32, Linux GTK4, macOS Cocoa, Web WASM, and TUI (`gui_widget_button`).*

Every preview below follows the same layout: one capture per platform, side by
side, so you can compare native appearance across desktop, web, and terminal at a glance.

## Compose a widget tree

Controls become an interface when you attach them to parents. This schematic
shows a possible settings window, not a new layout API: each arrow represents
`Ui::attach(parent, child)`, and the tab pages follow attachment order.

```mermaid
flowchart TD
    W["Window · Settings"] --> C["Container · vertical flow"]
    C --> T["Tabs · General / Advanced"]
    T --> G["GroupBox · General page"]
    T --> A["Container · Advanced page"]
    G --> L["Label · Display name"]
    G --> I["TextInput"]
    G --> K["Checkbox · Enable notifications"]
    A --> S["SpinBox · Retry count"]
    C --> B["Button · Save"]
```

*Figure 2: Parent-child composition using the shared widget vocabulary.*

For spacing, use `set_container_gap` between flow children and
`set_container_padding` around the container's content. For a titled group,
use `GroupBox`; for two simultaneously visible work areas, use `SplitPane`.
See [Container](#container), [Tabs](#tabs), and [SplitPane](#splitpane) for their
specific rules.

### Lifecycle at a glance

```mermaid
flowchart LR
    C["create / create_with"] --> A["attach to parent"]
    A --> S["show window"]
    S --> H["hide widget"]
    H --> S
    A --> R["remove widget + descendants"]
    S --> R
    H --> R
```

*Figure 3: The common create-attach-show path. Hiding preserves identity;
removing destroys the widget subtree. This is a usage guide, not a formal state machine.*

## Portable window, drag and timer foundations

Window options, drag sessions and timers have shared vocabulary, deterministic Mock behavior,
and native implementations on desktop backends where
supported. These APIs are always available on `Ui`, including with default
feature flags disabled; unsupported sub-features and non-desktop backends
(`Web`, `TUI`) report false capabilities and return typed
`GuiError::UnsupportedCapability` refusals without removing their existing
window, row-drag, or file-drop behavior.

### Window options and popup sessions

`Ui::{window_capabilities,set_window_options,window_options,dismiss_popup}`
operate on `Window` widgets. `WindowOptions` describes role, transient owner,
screen/anchored placement, decorations, stacking, focus, focus-loss dismissal,
opacity, rounded shape and show/hide effects. Invalid opacity, radius, missing
anchors or cyclic ownership fail before changing options.

Mock records options and simulates `PopupDismissed { widget_id, reason }`.
Configure a splash with `WindowRole::Splash`, no decorations,
`Stacking::AlwaysOnTop` and `WindowFocusPolicy::NoTake`, then use `Ui::show`;
there is no separate `show_splash` API. Programmatic hide/remove/dismiss stays
silent. Among native backends, Win32 supports `transient_ownership`,
`undecorated`, `always_on_top`, `uniform_translucency`, `shape_rounded`,
`anchored_popups`, `popup_focus_dismissal`, and `show_fade`
(`NATIVE_GUI_DISABLE_EXTENDED_WINDOWS=1` disables these extensions for refusal
tests); GTK4 supports `transient_ownership`, `undecorated`, and
`uniform_translucency`; Cocoa supports `transient_ownership`, `undecorated`,
`always_on_top`, and `uniform_translucency`; Web and TUI report
`WindowCapabilities::none()`. Unsupported options return typed
`GuiError::UnsupportedCapability`.

### Text and custom-MIME drag sessions

`Ui::{drag_capabilities,set_drag_source,set_drag_target_options}` configure
`DragSourceOptions` and `DragTargetOptions`. Text and custom-MIME payloads are
bounded to `MAX_DRAG_PAYLOAD_BYTES` (8 MiB); MIME kinds normalize to lowercase.
Targets declare accepted kinds and a `DropEffect`. Unsupported formats and
feedback fail explicitly rather than being silently discarded.

Mock supports one active session with ordered `DragSessionStarted`,
`DragEntered`, `DragMoved`, `DragExited` and exactly one `DragDropped` or
`DragCancelled`. Existing `DragStarted`, `Dropped` and `FilesDropped` event
shapes remain unchanged. Win32, GTK4, and Cocoa report `text: true`,
`custom_mime: true`, `drop_feedback: true`, and `preview: false` and emit the
ordered drag session events; Web and TUI report `DragCapabilities::none()`. Drag
image previews remain unavailable natively (`preview: false`) despite the Mock
resource foundation, not path substitutes.

### Bounded RGBA image resources

`ImageData::from_rgba(width,height,pixels)` accepts positive dimensions and
exact row-major RGBA8 bytes, with checked arithmetic. Each resource is bounded
to 64 MiB and all live resources in one `Ui` to 256 MiB.
`Ui::{image_resource_capabilities,load_image_resource,image_resource_is_live,
release_image_resource}` allocates monotonic `ImageResourceId`s. Failed loads
do not consume ids or bytes; failed releases preserve the live registry.
Mock retains pixels for readback; Win32, GTK4, Cocoa, Web, and TUI inherit
`ImageResourceCapabilities::none()` and return
`GuiError::UnsupportedCapability("image_resource_rgba")`. Encoded formats,
paths, `Image` binding, and drag previews are separate specialized consumers,
distinct from raw byte resource allocation.

### UI timers and virtual time

`Ui::{timer_capabilities,start_timer,start_widget_timer,cancel_timer}` allocate
stable `TimerId`s. `TimerSpec` supplies `first_delay`, optional nonzero `interval`
and `coalesce`. `TimerFired { timer, elapsed, missed }` reports time from start;
`missed` counts **additional skipped deadlines**, excluding the delivered fire.
Due notifications order by deadline then id and join the normal FIFO queue.

`TimerStopPolicy::RemoveOrHide` cancels a widget timer on hide or remove;
`Remove` cancels only on removal. Cancelling an expired one-shot or unknown id
returns `GuiError::Backend("Timer not found: {id}")`. Mock exposes
`advance_time(Duration)` and `now()`; `wait_event` advances to the next deadline
only after ordinary/scripted events drain, including in nested modal loops.
Win32, GTK4 (honoring `NATIVE_GUI_DISABLE_TIMERS=1`), and Cocoa report
`timers: true` and `widget_timers: true`; Web and TUI inherit
`TimerCapabilities::none()` and return
`GuiError::UnsupportedCapability("ui_timer")` / `"widget_timer"`.
`Ui::{motion_capabilities,start_motion,cancel_motion}` adds Mock linear motion:
positive `MotionSpec::duration`, 16 ms coalesced cadence, first tick
at `min(duration,16 ms)`, terminal progress 1.0 then one `MotionFinished`.
`MotionTicked` and `MotionFinished` route to the widget. Cancellation/removal
purges pending events; hiding preserves motion. Win32, GTK4, Cocoa, Web, and
TUI inherit `MotionCapabilities::none()` and refuse with `ui_motion`;
animated-image playback remains unimplemented natively.

Core and Mock unit tests live in
`crates/native-gui-core/src/{windowing,drag,timer,image_resource,motion}.rs`
and `crates/native-gui-mock`, alongside the desktop backend capability
contracts in `crates/native-gui/tests/{win32,gtk,cocoa}_contracts.rs`.

## Shared option model

Most widgets can use these shared APIs:
- `Ui::set_size(widget_id, width, height)`
- `Ui::set_flex_grow(widget_id, grow)` — share of the parent container's spare main-axis space on each layout pass (imperative twin of `Node::flex_grow`); a `set_size` request becomes the basis, so pinned panes still grow when a layout-root window is enlarged
- `Ui::set_min_size(widget_id, width, height)` / `Ui::min_size(widget_id)` — a layout minimum that, unlike `set_size`, pins neither axis: the pane keeps at least this footprint when the window shrinks and still stretches when it grows; `(0, 0)` clears it (see `docs/guides/resize-guidelines.md`). The floor reaches the backend: the shared layout pass honours it on every backend, and the Win32 **automatic** layout (used when the window is not a layout root, so layout never runs) now applies it as a `max(natural, minimum)` size floor too, including through its cross-axis cap, main-axis shrink and split-ratio stages. **Divergence:** the GTK and Cocoa native flow layouts size a child from `set_size` or its natural size and do not consult `set_min_size`, so on a non-layout-root window in those lanes a min-size-only widget falls back to its natural size — pin the geometry with `set_size` there. Layout roots also re-run their layout pass at the last window size before the next event poll after `show`/`hide`/`set_size`/`attach` invalidations
- `Ui::set_position(widget_id, x, y)`
- `Ui::set_background_color(widget_id, Color::rgb(r, g, b))` — GTK paints via CSS, Win32 paints child controls via `WM_CTLCOLOR*` brush props and flips push buttons to owner-draw so the face actually paints, Mock records the color.
- `Ui::set_text(widget_id, text)`

Widget lifecycle APIs (all widgets, all backends):
- `Ui::hide(widget_id)` — hides a widget without removing it (`Ui::show(...)` shows it again). `Ui::set_visible(widget_id, visible)` is the same pair as a boolean; `Ui::is_visible(widget_id)` is false when the widget or an ancestor is hidden
- `Ui::remove(widget_id)` — removes a widget and, recursively, its descendants
- `Ui::set_enabled(widget_id, enabled)` — enables/disables interaction (`WidgetSpec::enabled` records the state)
- `Ui::app_data_dir()` — platform app-data directory (XDG data home on Linux / `%APPDATA%` on Windows / `$HOME/Library/Application Support` on macOS / temp dir on Mock and TUI / `/local-storage` on Web) for persisting app state

Widget-family-specific APIs:
- Checkable: `Ui::set_checked(...)`
- Numeric/range: `Ui::set_value(...)`, `Ui::set_range(...)`, `Ui::set_step(...)`
- Selection: `Ui::set_selected_index(...)`
- Data views: `Ui::set_data_list_items(...)`, `Ui::set_data_grid_rows(...)`, `Ui::set_row_icons(...)` (row icons on `DataList`/`ListView`; an empty slice clears them)
- Clipboard: `Ui::copy_to_clipboard(...)`, `Ui::paste_from_clipboard(...)` — works on `DataList`/`ListView`/`DataGrid` and text widgets (`TextInput`/`TextArea`/`Label`); GTK, Win32, and Cocoa route through the OS clipboard (Win32 `CF_UNICODETEXT` via `OpenClipboard`/`GlobalAlloc`; Cocoa `NSPasteboard`), with an in-memory `Ui` mirror fallback when a lane has no platform clipboard
- Containers/layout: `Ui::set_container_direction(...)`, `Ui::set_container_scroll(...)`, `Ui::set_container_gap(...)`, `Ui::set_container_padding(...)`, `Ui::set_container_wrap(...)` (`ContainerWrap::{NoWrap, Wrap, WrapReverse}` on `Container`/`GroupBox`/`SplitPane`)
- Dialog/image/date/link: `Ui::set_alert_level(...)`, `Ui::set_image_source(...)`, `Ui::set_date_value(...)`, `Ui::set_link_url(...)`
- Tooltips: `Ui::set_tooltip(...)` (Mock, GTK, Win32, and Cocoa paint natively; Win32 uses per-widget `TOOLTIPS_CLASSW` controls — compile-verified on Windows CI; Cocoa uses `setToolTip:`). The Web lane sets the element's `title` attribute; TUI stores the string on the widget spec
- Accessibility: `Ui::set_accessible_name(...)`, `Ui::set_accessible_description(...)`, `Ui::accessibility(...)` — see [Accessibility metadata](#accessibility-metadata)

Event surface (`UiEvent`) relevant to widgets:
- `Clicked`
- `Toggled`
- `TextChanged` — the settled control value from user typing and editing; programmatic `Ui::set_text` calls are contractually silent across all backends to prevent reentrant feedback loops and cursor displacement (the GTK lane additionally coalesces high-frequency native edit bursts into one event carrying the final text).
- `TextSubmitted` (TextInput, Enter pressed)
- `SelectionChanged` — carries `selected: Option<String>` plus `index: Option<usize>`; prefer `index` for row identity (titles are not unique)
- Programmatic setters stay silent: `Ui::set_text`, `Ui::set_value`, `Ui::set_checked`, `Ui::set_selected_index`, and `Ui::set_selected_indices` write native state without raising events on any lane — events report user interaction that the backend did not write, matching the canonical Mock and Cocoa zero-echo contracts (`Ui::clear_selection` still emits its shared reset event)
- `Activated` — `{ widget_id, index }` row/line activation (double-click on `ListView`/`DataList`/`TreeView` rows and `DataGrid` lines)
- `ValueChanged` — numeric value changes resulting from user interaction (dragging a `Slider` thumb, clicking `SpinBox` steppers, or typing a number); programmatic `Ui::set_value` calls are contractually silent across all backends.
- `DateChanged`
- `LinkActivated`
- `ProgressChanged`
- `CloseRequested` — a window with `Ui::set_close_guard` enabled received an OS close request (the title-bar close button, Alt+F4, or the system menu); the window stays open until the app approves the close, typically after `Ui::show_confirm_dialog`
- `PointerDown`, `PointerMove`, `PointerUp` — Canvas pointer input. On return from
  `Ui`, `x` and `y` are widget-local logical pixels at the 96-DPI baseline: the
  shared event path divides backend coordinates by
  `max(Backend::widget_scale_factor(widget_id), 1.0)` exactly once. That backend
  method defaults to `1.0`; factors below `1.0` are identity. Use
  `Ui::logical_pointer_projection` only for raw positions outside `UiEvent`s, not
  for these already-normalized coordinates. Native-lane conformance is separate from
  this shared contract.
- `KeyDown`, `KeyUp` — raw keyboard input on any backend-owned widget with key name and modifier state (originally Canvas-only).
- `Char` — committed text (direct typing or IME result), one event per commit. Standard text controls report IME commits too: Win32 reads the composition result string and GTK observes the control's own input-method context instead of installing a second one.
- `CompositionChanged` — IME preedit lifecycle: `Some(preedit)` while composing, one `None` when the composition ends.

### From interaction to application state

```mermaid
flowchart LR
    N["Native interaction"] --> E["UiEvent"]
    E --> C["Registered Ui callbacks"]
    C --> R["Routes · optional translation"]
    R --> H["Application handler"]
    H --> M["Update application model"]
    M --> B["Bindings / Ui setters"]
    B --> W["Native widget state"]
```

*Figure 4: The handler-context runner delivers callbacks before the handler;
optional routing translates events into application messages.*

**Choose the right signal:**

| Interaction | Typical event | Use it for |
|---|---|---|
| Press a button | `Clicked` | Execute a command |
| Change a checkbox or radio option | `Toggled` | Store boolean/choice state |
| Edit a text control | `TextChanged` | Read the settled control value |
| Press Enter in a text input | `TextSubmitted` | Submit a field |
| Select or activate a row | `SelectionChanged` / `Activated` | Track selection / open the record |
| Adjust a slider or stepper | `ValueChanged` | Update a numeric setting |
| Type text, including an IME commit | `Char` | Observe committed text, not raw key names |

> **The Zero-Echo Contract.** Programmatic state setters
> (`set_text`, `set_value`, `set_checked`, `set_selected_index`, `set_selected_indices`,
> `set_date_value`) are contractually silent across all lanes: they write native widget
> state directly without simulating user input or synthesizing event callbacks. This prevents
> reentrant feedback cycles and cursor disruption when synchronizing application state with
> controls. Only user input gestures and accessibility actions emit mutation events
> (`Ui::clear_selection` and `Ui::focus` are the sole documented exceptions; see the
> formal contract below).

#### Programmatic-echo suppression contract

The shared event architecture strictly separates **user intent** from **programmatic mutation**:
- **User intent:** Signals generated by physical input (keystrokes, mouse clicks, slider drags, stepper presses) or accessibility assistive technologies produce `UiEvent`s delivered to `Ui::wait_event` / `Ui::poll_event` and registered callbacks.
- **Programmatic mutation:** APIs on `Ui` (e.g. `Ui::set_text`, `Ui::set_value`, `Ui::set_checked`, `Ui::set_selected_index`, `Ui::set_selected_indices`, `Ui::set_range`, `Ui::set_step`, `Ui::set_date_value`) execute application-directed state synchronization. Because the application already initiated the change, emitting an event back creates reentrant feedback loops, cursor position resets, and spurious validation triggers.

##### Setter vs. event contract matrix

| Setter API | Target widget(s) | Associated event | Contract | Reason |
|---|---|---|---|---|
| `Ui::set_text` | `TextInput`, `TextArea`, `RichText` | `TextChanged` | **Silent** | User typing emits `TextChanged` (GTK4 and Cocoa also emit `TextChanged` for `RichText`; Win32 emits `TextChanged` for `TextInput`/`TextArea` via `EN_CHANGE`); programmatic updates must not trigger echo callbacks or reset carets |
| `Ui::set_value` | `Slider`, `SpinBox`, `ProgressBar` | `ValueChanged` | **Silent** | User thumb drag or stepper click emits `ValueChanged`; programmatic updates write value silently |
| `Ui::set_checked` | `Checkbox`, `RadioButton` | `Toggled` | **Silent** | User clicks emit `Toggled`; programmatic toggles write check state silently |
| `Ui::set_selected_index` | `ComboBox`, `DataList`, `ListView`, `TreeView`, `Tabs` | `SelectionChanged` | **Silent** | User selection emits `SelectionChanged`; programmatic selection writes index silently |
| `Ui::set_selected_indices` | `DataList`, `ListView`, `TreeView`, `MultiSelect`, `DataGrid` | `MultiSelectionChanged` | **Silent** | User selection gestures emit `MultiSelectionChanged`; programmatic selection writes indices silently |
| `Ui::set_date_value` | `DatePicker`, `Calendar` | `DateChanged` / `CalendarDateSelected` | **Silent** | User date selection emits events; programmatic setter writes date silently |
| `Ui::set_range`, `Ui::set_step` | `Slider`, `SpinBox`, `ProgressBar` | None | **Silent** | Configuration mutators emit no events |
| `Ui::set_link_url` | `LinkLabel` | `LinkActivated` | **Silent** | User link clicks emit `LinkActivated`; setting destination URL is silent |
| `Ui::clear_selection` | Row widgets, `ComboBox` | `SelectionChanged` | **Emits event** | Shared `Ui` layer explicitly synthesizes `SelectionChanged { selected: None, index: None }` if selection was active |
| `Ui::focus` / `Backend::set_focus` | Any focusable widget | `FocusChanged` | **Emits event** | Focus transition is an environmental shift; Mock and Win32 report programmatic focus changes; GTK/Cocoa emit native focus transitions |
| `Backend::activate` | `Button`, `Dialog` | `Clicked`, dialog events | **Emits event** | Test and automation simulation helper explicitly modeling user activation |

##### Platform implementation and alignment status

1. **Headless Mock (`native-gui-mock`):** Canonical reference implementation. All programmatic setters (`set_text`, `set_value`, `set_checked`, `set_selected_index`, etc.) update internal `WidgetSpec` records with zero event emissions. Verified by unit tests in `native-gui-mock`.
2. **macOS Cocoa (`native-gui-cocoa`):** Naturally compliant. AppKit distinguishes target-action selectors (`action` on `NSSlider`, `NSButton`, `NSStepper`) and delegate callbacks (`controlTextDidChange:`) from programmatic mutators (`setStringValue:`, `setDoubleValue:`, `setState:`). Programmatic mutations do not invoke delegate methods or target actions.
3. **Windows Win32 (`native-gui-win32`):**
   - `Slider`: Naturally silent (`TBM_SETPOS` adjusts trackbar position without raising `WM_HSCROLL`).
   - `Checkbox` / `RadioButton`: Naturally silent (`BM_SETCHECK` does not raise `BN_CLICKED`).
   - `ComboBox`: Naturally silent (`CB_SETCURSEL` does not raise `CBN_SELCHANGE`).
   - `TextInput`, `TextArea`, `SpinBox`: Win32 edit controls dispatch `EN_CHANGE` via `WM_COMMAND` synchronously inside `SetWindowTextW`. The Win32 backend skips identical text writes; to preserve the zero-echo contract when text changes, programmatic calls suppress `EN_CHANGE` event generation during setter execution.
4. **Linux GTK4 (`native-gui-gtk`):**
   - `Checkbox`, `RadioButton`, `ComboBox`: Silenced via `without_echo` suppression depth counter around native `set_active` and `set_selected`.
   - `DataList`, `ListView`, `TreeView`: Silenced via user-gesture gate requiring preceding pointer/keyboard events (`wire_list_box_selection`).
   - `Slider`, `SpinBox`: Native `value-changed` signal fires synchronously on `set_value`; per this contract, native writes are wrapped in `without_echo` and the signal handler respects `echo_suppression`.
   - `TextInput`, `TextArea`, `RichText`: Native `changed` fires synchronously inside `GtkEntry::set_text` / `GtkTextBuffer::set_text`; `set_text` wraps the write in `without_echo` and the `changed` handlers drop the event (and any pending coalesced edit) while `echo_suppression` is held. Regression test: `programmatic_set_text_is_silent_but_native_edits_report`.
   - `TextInput`, `TextArea`: Native `changed` signals are bridged through `bridge_text_changes` via GLib idle callbacks (`idle_add_local_once`); per this contract, programmatic writes suppress idle emission so `set_text` does not echo `TextChanged`.

Blocking dispatch: `Ui::wait_event()` blocks inside the platform event system
(GTK main context / Win32 `GetMessageW`) until the next event, then returns it
after running the layout-root and callback hooks; `Ui::poll_event()` stays
non-blocking for legacy busy loops.

Handler-context runners: `Ui::run_until_closed_with(|ui, event| ...)`
and `Ui::dispatch_events_with(|ui, event| ...)` deliver `&mut Ui` to the
handler so widgets can be updated inline. Registered `Ui::on_*` callbacks run
before the handler for the same event, exactly like the `FnMut(UiEvent)`
variants; a handler may call any `Ui` API (re-entering a runner is prevented by
the borrow); events produced by a handler are queued and delivered on later
iterations, never dropped. Handlers return `LoopFlow::{Continue, Exit}` —
`Exit` stops `run_until_closed_with` (or the current `dispatch_events_with`
drain) early; `WindowClosed` always stops the loop after the handler sees it.
The `app` bootstrap (`app::run`) builds on this runner and mirrors the flow as
`app::AppFlow`.

Event routes: `Routes<M>` maps events on registered widget/menu ids
to application-defined messages, so apps answer typed messages instead of
matching `UiEvent` variants and comparing ids. Register fixed messages with
`Routes::on`/`on_menu` and payload-bearing events with
`on_event`/`on_menu_event`; `translate` matches menu selections by
`MenuItemId` first and every other widget-addressed event by `WidgetId`.
Routing is ignore-by-default (no route, or a mapper returning `None`, drops
the event) and re-registering an id replaces the earlier route.
`Ui::run_routed` / `Ui::dispatch_routed` pair the table with the handler
runners: registered `Ui::on_*` callbacks still fire before translation, a
callback and a matching route both run for the same event, and the handler
receives the typed message with `&mut Ui` plus `LoopFlow` control. The todo
board core is the reference adopter (`apps/native-gui-examples/examples/common/todo_board.rs`:
`BoardMessage` + `build_routes`).

Retained widget bindings: `Bindings` memoizes the last value written
per widget and performs the `Ui::set_*` call only when the value changed, so a
render pass that syncs the model unconditionally performs zero native work
when nothing changed. Five writers cover the common properties — `text`,
`checked`, `value`, `enabled`, `rows` — each returning whether it actually
wrote, with `writes()`/`skipped()` counters for tests. The flow is one-way
(model → widget); `Bindings::clear()` forgets the cache to force a full
rewrite after out-of-band widget changes. Two-way text binding stays
unshipped until the IME echo rules settle. The todo board
core is the reference adopter: its former per-column dirty flags are now
`Bindings`, with `mock_todo_board` asserting zero idle writes before and after
mutations.

### Reading current values

`Ui` mirrors user edits and programmatic writes into its widget model, so you
can read a control's current value without tracking every event yourself:
`Ui::text`, `Ui::is_checked`, `Ui::selected_index`, `Ui::selected_indices`,
`Ui::value` and `Ui::date_value`. Each returns `GuiError::WidgetNotFound` for
an unknown id.

### Debugging layout

`Ui::debug_layout(root)` returns an indented text dump of the computed layout:
id, kind, text, position and size. It flags `[ZERO-SIZE]` and `[hidden]`
nodes and shows `grow=` and `min=`. Print it when a widget doesn't appear or
a row collapses. For headless layout assertions,
`MockBackend::with_natural_sizes()` gives every widget kind a deterministic
natural size (for example, a button is 32 px high), so containers measure
their children the way native lanes do.

## Layout Node Field Mapping (native-gui → layout engine → wxSizer equivalent)

The declarative layout API (`native_gui::declarative::Node`, rendered via `DeclarativeUi::render`) combines flexbox and CSS Grid layout algorithms (backed by the repository-owned layout engine) with native container property forwarding. Desktop developers familiar with wxWidgets sizers (`wxBoxSizer`, `wxWrapSizer`, `wxGridBagSizer`, `wxFlexGridSizer`) can map concepts directly to `Node` fields and builder methods:

| native-gui `Node` Builder / Field | `Style` Property | wxWidgets Equivalent | Description & Behavior |
|---|---|---|---|
| `.size(w, h)` | `style.size` + `Ui::set_size` for Window | `wxWindow::SetSize` / fixed sizer dimensions | A Window with two explicit lengths forwards rounded positive logical pixels to the native backend before show. Invalid/non-finite/out-of-range window lengths fail before creation. Child lengths, auto/percentage windows and mixed relative/length window sizes retain layout-only behavior (app cleanup/native capture remains open). |
| `.align_self(AlignSelf)` / `align_self` | `style.align_self` | `wxALIGN_NOT`, `wxALIGN_CENTER`, `wxALIGN_RIGHT`, `wxALIGN_BOTTOM`, `wxEXPAND` in `wxSizer::Add(..., flags)` | Overrides cross-axis alignment for an individual child within flexbox/grid containers. |
| `.min_width(px)` / `min_width` | `style.min_size.width` + `Ui::set_min_size` | `wxWindow::SetMinSize(wxSize(w, -1))` / `wxSizer::SetItemMinSize` | Minimum width floor in logical pixels; forwarded to `Ui::set_min_size` so it survives layout resets and window shrinking. |
| `.max_width(px)` / `max_width` | `style.max_size.width` | `wxWindow::SetMaxSize(wxSize(w, -1))` | Maximum width ceiling in logical pixels; child will not stretch beyond this width. |
| `.min_height(px)` / `min_height` | `style.min_size.height` + `Ui::set_min_size` | `wxWindow::SetMinSize(wxSize(-1, h))` / `wxSizer::SetItemMinSize` | Minimum height floor in logical pixels; forwarded to `Ui::set_min_size` so it survives layout resets and window shrinking. |
| `.max_height(px)` / `max_height` | `style.max_size.height` | `wxWindow::SetMaxSize(wxSize(-1, h))` | Maximum height ceiling in logical pixels; child will not stretch beyond this height. |
| `.min_size(w, h)` | `style.min_size` + `Ui::set_min_size` | `wxWindow::SetMinSize(wxSize(w, h))` / `wxSizer::SetItemMinSize` | Sets both minimum width and minimum height in logical pixels. |
| `.max_size(w, h)` | `style.max_size` | `wxWindow::SetMaxSize(wxSize(w, h))` | Sets both maximum width and maximum height in logical pixels. |
| `.flex_grow(factor)` | `style.flex_grow` | `proportion` argument in `wxSizer::Add(child, proportion, flags, border)` | Proportion of excess main-axis space allocated to this item (0.0 = fixed/natural, >0.0 = expanding). |
| `.flex_shrink(factor)` / `flex_shrink` | `style.flex_shrink` | `wxRESERVE_SPACE_EVEN_IF_HIDDEN` / proportional shrinking | Relative rate at which the child contracts when container space is constrained (default 1.0). |
| `.flex_basis(dim)` / `flex_basis` | `style.flex_basis` | Initial item size before sizer distribution (`wxSizerItem::SetInitSize`) | Initial main-axis size before flex growth or shrinkage occurs. |
| `.size(w, h)` | `style.size` | `wxWindow::SetInitialSize(wxSize(w, h))` | Target size in logical pixels on both axes. |
| `.percent_size(w_pct, h_pct)` | `style.size` (`Dimension::percent`) | Proportional sizer sizing / percentage layouts | Size as a percentage of the parent container dimension. |
| `.flex_direction(dir)` | `style.flex_direction` + `ContainerDirection` | `wxBoxSizer(wxVERTICAL)` / `wxBoxSizer(wxHORIZONTAL)` | Primary flow direction (Row or Column); aligns with native backend container orientation. |
| `.flex_wrap(wrap)` | `style.flex_wrap` | `wxWrapSizer` | Wraps children onto subsequent lines when main-axis runs out of space. |
| `.align_items(align)` | `style.align_items` | Sizer-wide default cross-axis alignment (`wxALIGN_*`) | Cross-axis alignment for all children in this container line. |
| `.justify_content(justify)` | `style.justify_content` | Main-axis space distribution (e.g. `wxALIGN_CENTER_HORIZONTAL`) | Main-axis distribution across children (`SpaceBetween`, `Center`, `Start`, etc.). |
| `.align_content(align)` | `style.align_content` | Multi-line cross-axis distribution in `wxWrapSizer` | Cross-axis alignment of wrapped lines. |
| `.gap(w, h)` / `gap` | `style.gap` + `Ui::set_container_gap` | `wxBoxSizer::AddSpacer` / `wxGridSizer::SetHGap`/`SetVGap` | Inter-item spacing in logical pixels; forwarded to native flow containers (e.g. `GtkBox` spacing). |
| `.padding(val)` / `padding` | `style.padding` + `Ui::set_container_padding` | Sizer borders / margins (`wxALL`, border px) | Uniform inset around container children; forwarded to backend container CSS / insets. |
| `.margin(val)` | `style.margin` | Per-item sizer border (`wxALL`, `wxTOP`, etc.) | Outer margin around an individual child node. |
| `Spacer::new()` / `Node::spacer()` / `Node::stretch_spacer()` | `Container` with `flex_grow = 1.0` | `wxSizer::AddStretchSpacer(proportion)` | Expanding spacer that absorbs available container space to push adjacent controls apart. |
| `Spacer::fixed(w, h)` | `Container` with `size(w, h)` | `wxSizer::AddSpacer(size)` | Non-expanding spacer with fixed logical pixel dimensions. |
| `Grid::new()` / `Container::grid()` / `Node::grid()` | `Container` with `display = Display::Grid` | `wxGridBagSizer` / `wxFlexGridSizer` | CSS Grid container for tabular and cell-oriented layout structures. |

## Error contract

Operations that fail natively map to the shared `GuiError` enum:
- `UnsupportedWidget`: the backend has no mapping for the widget kind.
- `UnsupportedCapability`: the backend cannot satisfy a specific option or API (e.g. native stock icons on a headless backend). Callers should degrade gracefully.
- `ResourceExhausted`: the OS or backend refused an allocation due to resource pressure (e.g. GDI handles, window limits, canvas size limits). Callers can test for this with `error.is_resource_exhaustion()`. Backends may also report this as a `GuiError::Backend` string containing "OS resources exhausted" before they fully migrate.
- `Backend`: a native failure that does not fit the above categories.

## Accessibility metadata

Every widget carries portable accessibility metadata:
- `WidgetSpec.accessibility: AccessibilitySpec { name, description, role }` — the role is derived from the widget kind at creation time (`AccessibleRole::for_kind`); `name`/`description` start empty and native mappings fall back to the control's visible text where the platform derives one.
- `Ui::set_accessible_name(widget_id, name)` / `Ui::set_accessible_description(widget_id, description)` — update the shared spec and forward to the backend.
- `Ui::accessibility(widget_id) -> Option<&AccessibilitySpec>` — read-only access to the metadata.
- `WidgetSpec::with_accessible_name(...)` / `with_accessible_description(...)` — builders for declarative specs.
- `AccessibilityState::of(&WidgetSpec)` derives `enabled`/`checked`/`selected` at announcement time; `AccessibleRole::default_actions()` reports the action vocabulary (`press`, `toggle`, `increment`, `decrement`, `expand`, `collapse`, `open`, `select`).
- Tools inside a `Toolbar` are not widgets and carry no `AccessibilitySpec`; their per-tool announcement comes from `ToolSpec::accessible_label` / `ToolSpec::accessible_name()` instead (see [Toolbar](#toolbar)).
- `Backend::post_accessible_notification(widget_id, notification)` posts a dynamic
  state or focus notification; `AccessibleNotification` includes value/text
  changes, focus changes, and text announcements. The trait default is a
  documented best-effort no-op because some native controls announce their own
  changes and notification delivery is not a portable capability result. Mock
  records calls; Win32 maps them to `NotifyWinEvent` and UIA notifications,
  GTK4 maps them via `gtk::Accessible` properties and announcements, and Cocoa
  maps them to AppKit `NSAccessibility` notifications; Web and TUI inherit the
  trait no-op.

Backend contract: `Backend::set_accessible_name`/`set_accessible_description` default to a typed `GuiError::UnsupportedCapability` — a backend without a native accessibility bridge fails loudly instead of silently ignoring the request. Mock stores the metadata; Win32 serves it through `WM_GETOBJECT`/`IAccessible` for every widget kind — the backend-owned window classes answer directly and the standard controls are subclassed to serve the same shared metadata, with parent/sibling navigation and location resolved through window handles while the system standard object keeps providing children, values, and default actions; Cocoa applies the metadata through the `NSAccessibility` selectors for every mapped widget (`setAccessibilityLabel:`/`setAccessibilityHelp:` on create and on update, plus `setAccessibilityRole:` where AppKit derives no fitting role — captured examples in the [gallery](../screenshot-gallery.md); runtime evidence in [Cocoa contracts](../../crates/native-gui/tests/cocoa_contracts.rs)); GTK applies `Label` and `Description` through `gtk::Accessible::update_property` at creation and through the live setters, with AT-SPI tree evidence still pending on the Linux lane.

Example pair: `gui_access` / `mock_access` label a form's controls with accessible names/descriptions and render the live inspector readout — role, announced name, projected state, and the role's action vocabulary — with the Delete row flipping between available and unavailable as the disable toggle drives `set_enabled`; the Mock walkthrough is the CI oracle for the metadata and state-projection rules.

## Focus and tab order

Portable focus model:
- `Ui::set_focusable(widget_id, focusable)` — overrides the per-kind focusability default (`WidgetSpec.focusable`).
- `Ui::is_focusable(widget_id) -> Option<bool>` — resolved focusability (explicit override, else the per-kind default).
- `Ui::focus(widget_id)` / `Ui::focused() -> Option<WidgetId>` — programmatic focus and the current focus record.
- `Ui::focus_order() -> Vec<WidgetId>` — tab order: focusable widgets whose own and ancestors' `enabled` flags allow input, in creation order.
- `Ui::focus_next()` / `Ui::focus_previous()` — wrap-around traversal; returns the newly focused widget, or `None` when nothing is focusable.
- `UiEvent::FocusChanged { widget_id, focused }` — focus transitions (Mock and Win32 report every programmatic focus change; GTK/Cocoa emit the focus-in/out transitions they observe).

Backend contract: `Backend::set_focus`/`set_focusable` default to a typed `GuiError::UnsupportedCapability`, so a backend without a focus mapping fails loudly. Win32 applies `SetFocus`/`WS_TABSTOP` and bridges `WM_SETFOCUS`/`WM_KILLFOCUS` into `FocusChanged`, GTK4 applies `set_can_focus`/`grab_focus` and reports `GtkEventControllerFocus` enter/leave (including Xvfb focus tests in `crates/native-gui-gtk`), Cocoa checks `acceptsFirstResponder` and calls `makeFirstResponder:`, and TUI manages keyboard focus traversal (`next_focus`/`prev_focus`) -> `FocusChanged`; Web inherits `UnsupportedCapability`. Removing the focused widget clears the focus record.

Example pair: `gui_taborder` / `mock_taborder` demonstrate creation-order traversal, disabled-widget and disabled-subtree skipping, `set_focusable(false)` overrides, wrap-around in both directions, focus gain/loss logging, and focus removal; the Mock walkthrough is the CI oracle for the traversal rules.

## Keyboard, char, IME, and accelerator precedence

Portable keyboard contract:
- `UiEvent::KeyDown` / `KeyUp { widget_id, key, ctrl, shift, alt }` — raw strokes for every focusable widget the backend owns; `key` is a backend-defined logical name, not committed text.
- `UiEvent::Char { widget_id, text }` — committed text. One event per commit, potentially several scalars (IME result, dead-key sequence); control characters never surface.
- `UiEvent::CompositionChanged { widget_id, text: Option<String> }` — IME composition lifecycle. `Some(preedit)` (possibly empty at start) while composing, de-duplicated against the previous preedit; one `None` ends the composition for both commits and cancels.

Ordering contract: a text-producing stroke reports `KeyDown` → `Char` → `KeyUp`. IME commits may arrive without a preceding `KeyDown` (candidate chosen with the pointer); the relative order of a commit `Char` and the ending `CompositionChanged(None)` is platform-defined (Win32 commits first, GTK clears the preedit first), so apps must not depend on it.

Accelerator precedence: a registered menu accelerator claims its stroke — the app receives `MenuItemSelected` and no `KeyDown`/`Char` for it, and the would-be character is dropped; the `KeyUp` still arrives so apps can clear pressed-key state. Unclaimed strokes reach the focused widget.

Text-editing strokes are the exception: while a `TextInput`/`TextArea` holds focus, clipboard and undo commands (Ctrl+C/X/V/Z/Y/A), Delete, and Backspace stay with the control and never fire a registered accelerator — a rename field keeps pasting text even though the app's Paste command is bound. The exception matches GTK, where the focused widget handles those keys before application accelerators; the Win32 pump applies it in `is_text_editing_stroke` (runtime-tested by `text_editing_strokes_stay_with_the_focused_text_control`). Function keys, Alt combinations, and every other stroke keep the precedence contract above.

Access keys: shared menu labels mark the mnemonic with `&` before the character (`"&File"`, `"New &Folder"`); `&&` writes a literal `&`. `menus::translate_access_keys(label, style)` translates a marker per lane — `AccessKeyStyle::Ampersand` keeps the Win32-native spelling (Alt opens the menu), `Underscore` rewrites `&X` to `_X` for GTK's underline convention, and `Plain` strips it for macOS, whose menus have no mnemonic underlines. Win32 passes the label through unchanged; the GTK and Cocoa backends translate at menu creation.

Backend coverage: Win32 bridges `WM_KEYDOWN`/`WM_KEYUP` (and the `WM_SYS*` variants) from both the backend-owned windows and the standard-control subclass, joins surrogate-pair `WM_CHAR` into one `Char`, and reads IME preedits through `ImmGetCompositionStringW` at pump time (runtime-tested with `keyboard_text_input_follows_the_ordering_contract`, `menu_accelerators_take_precedence_over_widget_keys`, `ime_composition_lifecycle_reports_preedit_and_end`); GTK attaches an `EventControllerKey` to focusable widgets and bridges the canvas `IMMulticontext` commit/preedit signals; Cocoa reports the canvas `keyDown:`/`keyUp:` plus its committed characters, with full `NSTextInputClient` IME coverage still to come. The GTK/macOS lanes carry implementation only and await their CI smokes; standard text controls also report committed text through `Char`: Win32 snapshots the IME result string (`GCS_RESULTSTR`) in the standard-control subclass — where `Edit`/`TextArea` handle compositions internally and never emit `WM_CHAR` for them, while direct typing keeps its single `WM_CHAR` path — and GTK observes the widget's own `IMMulticontext` through its internal `EventControllerKey`, so no second context is installed; `TextChanged` remains the value-level signal. The Mock oracle is `crates/native-gui/tests/functional_flow.rs::functional_keyboard_text_and_ime_events_preserve_contract`.

Example pair: `gui_keyboard` / `mock_keyboard` show the live stream — `KeyDown` → `Char` → `KeyUp`, preedits and commits, the guard rules (duplicate composition end marker, stray `KeyUp`), and the rendered counters; the Mock walkthrough pushes the same streams through the real `MockBackend` queue.

Caret contract (documentation only): caret geometry for custom editors is owned by the text/Canvas work — `Canvas` text layout and `StyledText` supply caret position and metrics; the keyboard events above are the input half, and no caret engine or caret event exists in the shared API yet.

## Theme tokens

Portable theming model:
- `Ui::set_theme(theme)` / `Ui::set_theme_mode(ThemeMode::Light | ThemeMode::Dark)` — replaces the active resolved token set; `Ui::theme()` / `Ui::theme_mode()` read it back.
- `Theme` tokens: `colors` (background, surface, text, text_muted, accent, border, warning, error), `spacing` (xs/sm/md/lg/xl in logical pixels), `typography` (body/label/title/heading sizes in points). `Theme::light()`/`Theme::dark()` are the built-in sets; `Theme::for_mode` resolves one.
- Per-widget overrides: `Ui::set_theme_override(widget_id, ThemeOverride::{Background, Foreground, Padding, FontSize})`, `Ui::theme_overrides(widget_id)`, `Ui::clear_theme_overrides(widget_id)`.

Backend contract: `Backend::set_theme`/`set_theme_override`/`clear_theme_overrides` default to a typed `GuiError::UnsupportedCapability`, so backends without a mapping fail loudly; `MockBackend` records the resolved theme and overrides. Native application:
- **GTK**: one display `CssProvider` is rebuilt from the tokens — window/surface/text/border colors, `font-size` for typography, and padding rules for the spacing scale, plus `.native-gui-{title,heading,muted,accent,warning,error}` utility classes. Overrides become per-widget CSS classes and `clear_theme_overrides` removes them.
- **Win32**: the window fills from a theme brush in `WM_ERASEBKGND`, controls answer `WM_CTLCOLOR*` with the theme text/surface colors (static labels inherit the nearest themed ancestor's brush), typography becomes the control font, and windows get the immersive dark title bar where the OS supports it. `ThemeOverride::{Background, Foreground, FontSize}` map to brushes, text color, and fonts; `Padding` reports `UnsupportedCapability` (windowed controls have no portable padding knob).
- **Cocoa**: the window background takes the theme `NSColor`, the app adopts `NSAppearanceNameAqua`/`NSAppearanceNameDarkAqua`, text controls take `setTextColor:`/`setFont:`, and overrides layer on top; `Padding` reports `UnsupportedCapability`.

The backends re-apply recorded per-widget overrides after a theme or mode switch, so switching modes never clobbers them. Styling example: `apps/native-gui-examples/examples/gui_widget_theme.rs` applies the dark theme at startup, switches modes from a button, and shows foreground, font-size, and background overrides.

System light/dark detection:
- `Ui::theme_capabilities()` returns `ThemeCapabilities { system_detection, change_events }`. A backend without detection reports `ThemeCapabilities::none()` (the trait default) and `Ui::system_theme_mode()` returns `None` instead of guessing.
- `Ui::system_theme_mode()` reads the OS preference: Win32 `AppsUseLightTheme` under `HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize`, GTK `gtk-theme-name` / `gtk-application-prefer-dark-theme`, Cocoa `NSApp.effectiveAppearance`. The Mock never reads the OS: `MockBackend::inject_system_theme_mode(mode)` records a mode, flips the capability flags on, and queues the transition event.
- `UiEvent::ThemeChanged { mode }` reports real light/dark transitions (backends de-duplicate): Win32 re-reads the registry on `WM_SETTINGCHANGE`, GTK listens to `gtk-theme-name` / `gtk-application-prefer-dark-theme` notifications, and Cocoa observes `AppleInterfaceThemeChangedNotification`. The event is informational — the active `Theme` is unchanged until the app decides to follow the system with `Ui::set_theme_mode`.

## Stock art and icon provider

Role-based icon lookup with DPI variants and theme-aware resolution:

- `IconRole` — 40 portable stock roles: the action set (`New`, `Open`, `Save`, `Close`, `Delete`, `Copy`, `Paste`, `Undo`, `Redo`, `Refresh`, `Search`, `Preferences`, `Home`, `Folder`, `File`, `Information`, `Warning`, `Error`, `Question`, `Help`, `Play`, `Stop`, `NavigateBack`, `NavigateForward`, `NavigateUp`, `Application`) and the formatting set added for the MarkPad editor (`FormatBold`, `FormatItalic`, `FormatStrikethrough`, `FormatCode`, `FormatHeading`, `ListBulleted`, `ListNumbered`, `ListTask`, `Quote`, `InsertLink`, `InsertImage`, `InsertTable`, `InsertRule`, `ThemeToggle`), each with a stable `as_str()` identifier, a freedesktop `xdg_name()`, and a deterministic portable glyph. `IconRole::ALL` is the enumeration canary for coverage tests.
- `IconSize` — DPI variants `Small` (16 logical px) and `Large` (32 logical px); `pixels()` returns the base edge.
- `Ui::stock_icon(role, size)` / `Ui::stock_icon_at_scale(role, size, scale)` — resolve a portable raster (`StockIcon { role, size, mode, scale, source, width, height, pixels }`). The palette follows the active theme mode (severity roles use `warning`/`error`, actions use `accent`, structure uses `text`, cut-outs use `surface`), so light and dark mode yield different pixels from the same role; `scale` models the display density (1 = 96 dpi, clamped to 1..=4) and the raster edge is `size.pixels() * scale`. Rendering is deterministic and dependency-free.
- `StockIcon::to_bmp(background)` — encodes the raster as a 24-bit BMP with straight alpha composited over `background`; `Image` widgets decode BMP on every lane, which is the bridge to `Ui::set_image_source` until typed image resources accept pixels directly.
- `Ui::native_stock_icon(role, size)` — the lane's OS-native tier: Win32 resolves `Application`/`Error`/`Warning`/`Information`/`Folder`/`File`/`Delete`/`Search`/`Help`/`Preferences` through `SHGetStockIconInfo` shell stock icons (both DPI variants; `HICON` decoded to RGBA) and `Question` through the legacy `IDI_QUESTION` resource via `LoadImageW` + `GetIconInfo`; GTK looks the role's `xdg_name()` up in the icon theme and falls back to the `-symbolic` rendition when the theme ships only that (modern Adwaita serves most action names symbolically), with GTK's `image-missing` fallback rejected as a non-match; Cocoa resolves SF Symbols on macOS 11+ (`doc.badge.plus`, `magnifyingglass`, `trash`, …) with `NSImageName*` assets (`NSApplicationIcon`, `NSFolder`, `NSInfo`, `NSCaution`, `NSTrashEmpty`, `NSHomeTemplate`) as the pre-11 fallback. Lanes without a mapping for a role return the typed `GuiError::UnsupportedCapability` with the role and size in the message — never a fabricated placeholder; the portable renderer covers every role on every lane.
- `Ui::art_capabilities()` — `ArtCapabilities { native_icons, dpi_variants, theme_aware }`, describing the native tier only (the trait default is `none()`; Mock and headless lanes report no OS art). `theme_aware` is `false` where system art ignores the application `ThemeMode`.

Example pair: `gui_artprov` / `mock_artprov` show ten roles in both DPI variants at 2x, Light/Dark buttons that re-resolve every preview, and ten native-tier probes (the shell-backed object/action roles plus the severities) that render the system icon where one exists and the typed capability message otherwise; the Mock walkthrough runs 21 scenarios over role/size/mode coverage, determinism, the BMP bridge, idle-render no-ops, and the capability error contract.

## Widget details

Each entry keeps the same lookup pattern: **purpose → options → APIs → events
→ source → code example → preview**. Previews reuse canonical assets without creating a second capture
inventory. Options are metadata fields on `WidgetSpec`; an API being listed
does not imply every backend supports every option.

The code examples are short excerpts. Each one assumes a `ui: Ui<_>` and a
`window` created earlier, and shows the event handling as a `match` you would
put in your event loop or `App::update`. They are compiled and run against the
Mock backend as part of the doctests (`cargo test -p native-gui --doc`), so they
stay in step with the API. The PropertyGrid, StyledText and WebView examples
only run when their features are on:
`cargo test -p native-gui --doc --features advanced-controls,webview`.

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
  - `Ui::attach_context_menu(widget_id, menu_id)` — right-click popup menu on any widget (Mock/GTK/Win32/Cocoa); selections emit `UiEvent::MenuItemSelected`
  - `Ui::set_menu_item_enabled(item_id, enabled)` — enables/disables a menu item so state-dependent commands (Undo/Redo/Clear) grey out; Mock/GTK/Win32/Cocoa mappings, typed `UnsupportedCapability` elsewhere
  - `Ui::set_menu_item_text(item_id, text)`, `Ui::insert_menu_item(menu_id, index, text)`, `Ui::insert_menu_item_with_shortcut(...)`, `Ui::remove_menu_item(item_id)`, and `Ui::remove_submenu(menu_id)` — mutable menu rows for session-driven lists; Mock and Win32 implement the full contract, GTK updates its live `gio::Menu` models in place (a relabel is a remove + insert at the same slot with the row's action and accelerator kept, an insert lands at the requested index with a past-the-end append, a remove drops the row plus its action, and `remove_submenu` detaches the subtree and its actions), and Cocoa updates its live `NSMenu` items and subtrees in place (validated by `dynamic_menu_smoke`)
  - `Ui::set_row_drag(widget_id, source, target)` — row drag-source/drop-target on `ListView`/`DataList`/`DataGrid`/`TreeView`; drags emit `UiEvent::DragStarted`, drops emit `UiEvent::Dropped`. A drag starts on press plus pointer movement past the system drag threshold, so double-click stays a pure activation (`UiEvent::Activated`) on every backend; the Win32 release resolves the drop target under the pointer, so rows drag across controls (grid → tree/places). On GTK4, the drag carries the row under the pointer, selecting it first. Drops onto a row report that row's index, and drops below the last row or onto an empty list report the row count, which appends
  - `Ui::set_file_drop_target(widget_id, enabled)` — enables external file drops on Mock/GTK/Win32/Cocoa; drops emit `UiEvent::FilesDropped { widget_id, paths }`. On Cocoa the window delegate receives Finder drags and routes each one to the innermost registered widget under the pointer (or to the window when the window itself is registered); disabling unregisters the target.
  - `Ui::show_confirm_dialog(title, message) -> token` — modal Yes/No dialog; the answer arrives as `UiEvent::DialogResponse { token, confirmed }`
  - `Ui::set_close_guard(window_id, guarded)` — intercepts the OS close request on Mock, GTK, Win32, and Cocoa (other lanes return `UnsupportedCapability`); a guarded window emits `UiEvent::CloseRequested` instead of closing, and the app approves a close by clearing the guard and calling `Ui::remove`
  - `Ui::reparent(widget_id, new_parent)` — moves a widget under another parent without destroying it (self- and cycle-parenting are rejected)
- Events:
  - `UiEvent::CloseRequested`
  - `UiEvent::WindowClosed`
  - `UiEvent::WindowResized`
  - `UiEvent::FilesDropped { widget_id, paths }`
- Example: [gui_widget_window.rs](../../apps/native-gui-examples/examples/gui_widget_window.rs)

**Code example**

```rust
# use native_gui::prelude::*;
# use native_gui::*;
# fn main() -> GuiResult<()> {
# let mut ui = Ui::new(MockBackend::default());
let window = ui.create(WidgetKind::Window, Some("Settings"))?;
ui.set_size(window, 480, 320)?;
ui.set_layout_root(window)?;
// Ask before closing: the window reports CloseRequested instead of closing.
ui.set_close_guard(window, true)?;
ui.show(window)?;

# let event = UiEvent::CloseRequested { widget_id: window };
match event {
    UiEvent::CloseRequested { widget_id } if widget_id == window => {
        // Save or confirm here, then let the window go.
        ui.set_close_guard(window, false)?;
        ui.remove(window)?;
    }
    _ => {}
}
# Ok(())
# }
```

| Windows · Win32 | Linux · GTK4 | macOS · Cocoa | Web · WASM | TUI · Cell Grid |
|---|---|---|---|---|
| [<img src="../screenshots/windows/widgets/gui_widget_window.png" alt="Win32 top-level window example" width="180">](../screenshots/windows/widgets/gui_widget_window.png) | [<img src="../screenshots/linux/widgets/gui_widget_window.png" alt="GTK4 top-level window example" width="180">](../screenshots/linux/widgets/gui_widget_window.png) | [<img src="../screenshots/macos/widgets/gui_widget_window.png" alt="Cocoa top-level window example" width="180">](../screenshots/macos/widgets/gui_widget_window.png) | [<img src="../screenshots/web/widgets/gui_widget_window.png" alt="Web gui_widget_window example" width="180">](../screenshots/web/widgets/gui_widget_window.png) | [<img src="../screenshots/tui/widgets/gui_widget_window.png" alt="TUI gui_widget_window example" width="180">](../screenshots/tui/widgets/gui_widget_window.png) |

*Preview: A top-level window (Windows Win32, Linux GTK4, macOS Cocoa, Web WASM, and TUI; `gui_widget_window`).*

### Container

- Kind: `WidgetKind::Container`
- Purpose: generic parent layout container.
- Key options:
  - `container_direction` (`Vertical`/`Horizontal`, defaults vertical on `WidgetSpec::new`).
  - `container_scroll_vertical`, `container_scroll_horizontal`.
  - `container_gap`, `container_padding` (uniform logical pixels, negatives clamp to 0).
- Common APIs:
  - `Ui::set_container_direction(...)`
  - `Ui::set_container_scroll(...)`
  - `Ui::set_container_gap(...)` (uniform spacing between flow children)
  - `Ui::set_container_padding(...)` (uniform inset between the edges and the flow children)
  - `Ui::set_container_wrap(...)` (`ContainerWrap::{NoWrap, Wrap, WrapReverse}`)
  - `Ui::attach(parent, child)`
- Events: none container-specific.
- Layout mapping: the model keeps the layout tree in sync on both axes; GTK maps the gap to the container box's `spacing` and the padding to a per-widget CSS rule, the Win32 planner replaces its default 8 px flow gap and insets the content box, and position-driven lanes honour the computed layout. `SplitPane` keeps its ratio semantics and refuses both setters with the typed `UnsupportedWidget` guard.
- GTK computed-layout note: non-scrolling container viewports bound
  descendant minima without showing scrollbars; explicitly enabled scrolling
  retains its native policy. Manual unsized containers keep natural sizing.
  `WindowResized` samples the content allocation below the native menu bar,
  including when an unpositioned flow root needs no fixed layer.
- Example: [gui_widget_container.rs](../../apps/native-gui-examples/examples/gui_widget_container.rs). Related: [gui_widget_container_directions.rs](../../apps/native-gui-examples/examples/gui_widget_container_directions.rs), [gui_widget_container_scroll.rs](../../apps/native-gui-examples/examples/gui_widget_container_scroll.rs)

**Code example**

```rust
# use native_gui::prelude::*;
# use native_gui::*;
# fn main() -> GuiResult<()> {
# let mut ui = Ui::new(MockBackend::default());
# let window = ui.create(WidgetKind::Window, Some("Demo"))?;
let column = ui.create(WidgetKind::Container, None)?;
ui.set_container_direction(column, ContainerDirection::Vertical)?;
ui.set_container_gap(column, 8)?;
ui.set_container_padding(column, 16)?;
ui.attach(window, column)?;

let row = ui.create(WidgetKind::Container, None)?;
ui.set_container_direction(row, ContainerDirection::Horizontal)?;
ui.set_container_wrap(row, ContainerWrap::Wrap)?;
ui.attach(column, row)?;
for name in ["Cut", "Copy", "Paste"] {
    let button = ui.create(WidgetKind::Button, Some(name))?;
    ui.attach(row, button)?;
}
# Ok(())
# }
```

| Windows · Win32 | Linux · GTK4 | macOS · Cocoa | Web · WASM | TUI · Cell Grid |
|---|---|---|---|---|
| [<img src="../screenshots/windows/widgets/gui_widget_container.png" alt="Win32 container grouping child controls" width="180">](../screenshots/windows/widgets/gui_widget_container.png) | [<img src="../screenshots/linux/widgets/gui_widget_container.png" alt="GTK4 container grouping child controls" width="180">](../screenshots/linux/widgets/gui_widget_container.png) | [<img src="../screenshots/macos/widgets/gui_widget_container.png" alt="Cocoa container grouping child controls" width="180">](../screenshots/macos/widgets/gui_widget_container.png) | [<img src="../screenshots/web/widgets/gui_widget_container.png" alt="Web gui_widget_container example" width="180">](../screenshots/web/widgets/gui_widget_container.png) | [<img src="../screenshots/tui/widgets/gui_widget_container.png" alt="TUI gui_widget_container example" width="180">](../screenshots/tui/widgets/gui_widget_container.png) |

*Preview: Parent-child layout (Windows Win32, Linux GTK4, macOS Cocoa, Web WASM, and TUI; `gui_widget_container`).*

### Label

- Kind: `WidgetKind::Label`
- Purpose: display non-editable text.
- Key options: `text`, `size`, `position`, `background_color`,
  `label_alignment` (`LabelAlignment::{Left, Center, Right}`, default `Left`),
  and `label_wrap` (`LabelWrap::{None, Word, Char, WordChar}`, default `None`).
- Common APIs: `Ui::set_text(...)`, `Ui::set_label_alignment(...)`,
  `Ui::set_label_wrap(...)`, `Ui::set_monospace(...)`, and `Ui::set_font(...)`.
- Wrapping: GTK4 uses Pango's word/character modes; Win32 retains the original
  text and recomputes measured GDI line breaks when text or width changes.
  Mock stores the requested values. Cocoa applies `setAlignment:` and the cell's
  `setWraps:` / `setLineBreakMode:` (`None` clips; `Word` and `WordChar` wrap at
  word boundaries; `Char` wraps at character boundaries).
- Events: none label-specific.
- Example: [gui_widget_label.rs](../../apps/native-gui-examples/examples/gui_widget_label.rs)

**Code example**

```rust
# use native_gui::prelude::*;
# use native_gui::*;
# fn main() -> GuiResult<()> {
# let mut ui = Ui::new(MockBackend::default());
# let window = ui.create(WidgetKind::Window, Some("Demo"))?;
let label = ui.create(WidgetKind::Label, Some("Changes are saved automatically."))?;
ui.set_label_alignment(label, LabelAlignment::Center)?;
ui.set_label_wrap(label, LabelWrap::Word)?;
ui.attach(window, label)?;

// Labels are updated from code; they don't raise their own events.
ui.set_text(label, "All changes saved.")?;
# Ok(())
# }
```

| Windows · Win32 | Linux · GTK4 | macOS · Cocoa | Web · WASM | TUI · Cell Grid |
|---|---|---|---|---|
| [<img src="../screenshots/windows/widgets/gui_widget_label.png" alt="Win32 static text label example" width="180">](../screenshots/windows/widgets/gui_widget_label.png) | [<img src="../screenshots/linux/widgets/gui_widget_label.png" alt="GTK4 static text label example" width="180">](../screenshots/linux/widgets/gui_widget_label.png) | [<img src="../screenshots/macos/widgets/gui_widget_label.png" alt="Cocoa static text label example" width="180">](../screenshots/macos/widgets/gui_widget_label.png) | [<img src="../screenshots/web/widgets/gui_widget_label.png" alt="Web gui_widget_label example" width="180">](../screenshots/web/widgets/gui_widget_label.png) | [<img src="../screenshots/tui/widgets/gui_widget_label.png" alt="TUI gui_widget_label example" width="180">](../screenshots/tui/widgets/gui_widget_label.png) |

*Preview: Non-editable text (Windows Win32, Linux GTK4, macOS Cocoa, Web WASM, and TUI; `gui_widget_label`).*

### Button

- Kind: `WidgetKind::Button`
- Purpose: clickable action control.
- Key options: `text`, `size`, `position`, `background_color`, `icon` (optional `IconRole`).
- Common APIs: `Ui::set_text(...)`, `Ui::set_icon(...)`.
- Events: `UiEvent::Clicked`.
- Icon: `Ui::set_icon(widget_id, Some(IconRole))` renders the portable art provider's raster beside the label on every lane (GTK child composition, Win32 `Button_SetImageList` image list, Cocoa `NSButton.setImage:`), theme-resolved when set like the toolbar tools; `None` clears it. The icon is additive to the text (no icon-only mode), and non-button kinds reject the call with `UnsupportedWidget("set_icon")`.
- Example: [gui_widget_button.rs](../../apps/native-gui-examples/examples/gui_widget_button.rs)

**Code example**

```rust
# use native_gui::prelude::*;
# use native_gui::*;
# fn main() -> GuiResult<()> {
# let mut ui = Ui::new(MockBackend::default());
# let window = ui.create(WidgetKind::Window, Some("Demo"))?;
let save = ui.create(WidgetKind::Button, Some("Save"))?;
ui.set_icon(save, Some(IconRole::Save))?; // stock art from the platform theme
ui.attach(window, save)?;

# let event = UiEvent::Clicked { widget_id: save };
match event {
    UiEvent::Clicked { widget_id } if widget_id == save => {
        // Save the document.
    }
    _ => {}
}
# Ok(())
# }
```

| Windows · Win32 | Linux · GTK4 | macOS · Cocoa | Web · WASM | TUI · Cell Grid |
|---|---|---|---|---|
| [<img src="../screenshots/windows/widgets/gui_widget_button.png" alt="Win32 window with a native Press button" width="180">](../screenshots/windows/widgets/gui_widget_button.png) | [<img src="../screenshots/linux/widgets/gui_widget_button.png" alt="GTK4 window with a native Press button" width="180">](../screenshots/linux/widgets/gui_widget_button.png) | [<img src="../screenshots/macos/widgets/gui_widget_button.png" alt="Cocoa window with a native Press button" width="180">](../screenshots/macos/widgets/gui_widget_button.png) | [<img src="../screenshots/web/widgets/gui_widget_button.png" alt="Web window with a native Press button" width="180">](../screenshots/web/widgets/gui_widget_button.png) | [<img src="../screenshots/tui/widgets/gui_widget_button.png" alt="TUI window with a native Press button" width="180">](../screenshots/tui/widgets/gui_widget_button.png) |

*Preview: A push button (Windows Win32, Linux GTK4, macOS Cocoa, Web WASM, and TUI; `gui_widget_button`).*

### RadioButton

- Kind: `WidgetKind::RadioButton`
- Purpose: toggleable option selector (radio-style semantics by backend).
- Key options:
  - `text`
  - `checked`
  - optional metadata `group_name` (for grouping semantics).
- Common APIs: `Ui::set_checked(...)`, `Ui::set_text(...)`.
- Events: `UiEvent::Toggled`.
- Example: [gui_widget_radio_button.rs](../../apps/native-gui-examples/examples/gui_widget_radio_button.rs)

**Code example**

```rust
# use native_gui::prelude::*;
# use native_gui::*;
# fn main() -> GuiResult<()> {
# let mut ui = Ui::new(MockBackend::default());
# let window = ui.create(WidgetKind::Window, Some("Demo"))?;
let group = ui.create(WidgetKind::Container, None)?;
ui.set_container_direction(group, ContainerDirection::Vertical)?;
ui.attach(window, group)?;

let small = ui.create(WidgetKind::RadioButton, Some("Small"))?;
let medium = ui.create(WidgetKind::RadioButton, Some("Medium"))?;
let large = ui.create(WidgetKind::RadioButton, Some("Large"))?;
for radio in [small, medium, large] {
    ui.attach(group, radio)?;
}
ui.set_checked(medium, true)?;

# let event = UiEvent::Toggled { widget_id: large, checked: true };
match event {
    UiEvent::Toggled { widget_id, checked: true } if widget_id == large => {
        // "Large" is now the selected size.
    }
    _ => {}
}
# Ok(())
# }
```

| Windows · Win32 | Linux · GTK4 | macOS · Cocoa | Web · WASM | TUI · Cell Grid |
|---|---|---|---|---|
| [<img src="../screenshots/windows/widgets/gui_widget_radio_button.png" alt="Win32 radio-style option control" width="180">](../screenshots/windows/widgets/gui_widget_radio_button.png) | [<img src="../screenshots/linux/widgets/gui_widget_radio_button.png" alt="GTK4 radio-style option control" width="180">](../screenshots/linux/widgets/gui_widget_radio_button.png) | [<img src="../screenshots/macos/widgets/gui_widget_radio_button.png" alt="Cocoa radio-style option control" width="180">](../screenshots/macos/widgets/gui_widget_radio_button.png) | [<img src="../screenshots/web/widgets/gui_widget_radio_button.png" alt="Web gui_widget_radio_button example" width="180">](../screenshots/web/widgets/gui_widget_radio_button.png) | [<img src="../screenshots/tui/widgets/gui_widget_radio_button.png" alt="TUI gui_widget_radio_button example" width="180">](../screenshots/tui/widgets/gui_widget_radio_button.png) |

*Preview: Radio-style selection (Windows Win32, Linux GTK4, macOS Cocoa, Web WASM, and TUI; `gui_widget_radio_button`).*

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
- Events: `UiEvent::ValueChanged` (user dragging or thumb interaction; programmatic `Ui::set_value` is silent).
- Example: [gui_widget_slider.rs](../../apps/native-gui-examples/examples/gui_widget_slider.rs)

**Code example**

```rust
# use native_gui::prelude::*;
# use native_gui::*;
# fn main() -> GuiResult<()> {
# let mut ui = Ui::new(MockBackend::default());
# let window = ui.create(WidgetKind::Window, Some("Demo"))?;
let volume = ui.create(WidgetKind::Slider, None)?;
ui.set_range(volume, 0, 100)?;
ui.set_step(volume, 5)?;
ui.set_value(volume, 40)?; // programmatic changes don't raise ValueChanged
ui.attach(window, volume)?;

# let event = UiEvent::ValueChanged { widget_id: volume, value: 55 };
match event {
    UiEvent::ValueChanged { widget_id, value } if widget_id == volume => {
        println!("volume is now {value}");
    }
    _ => {}
}
# Ok(())
# }
```

| Windows · Win32 | Linux · GTK4 | macOS · Cocoa | Web · WASM | TUI · Cell Grid |
|---|---|---|---|---|
| [<img src="../screenshots/windows/widgets/gui_widget_slider.png" alt="Win32 numeric slider with a draggable thumb" width="180">](../screenshots/windows/widgets/gui_widget_slider.png) | [<img src="../screenshots/linux/widgets/gui_widget_slider.png" alt="GTK4 numeric slider with a draggable thumb" width="180">](../screenshots/linux/widgets/gui_widget_slider.png) | [<img src="../screenshots/macos/widgets/gui_widget_slider.png" alt="Cocoa numeric slider with a draggable thumb" width="180">](../screenshots/macos/widgets/gui_widget_slider.png) | [<img src="../screenshots/web/widgets/gui_widget_slider.png" alt="Web gui_widget_slider example" width="180">](../screenshots/web/widgets/gui_widget_slider.png) | [<img src="../screenshots/tui/widgets/gui_widget_slider.png" alt="TUI gui_widget_slider example" width="180">](../screenshots/tui/widgets/gui_widget_slider.png) |

*Preview: A numeric range control (Windows Win32, Linux GTK4, macOS Cocoa, Web WASM, and TUI; `gui_widget_slider`).*

### SpinBox

- Kind: `WidgetKind::SpinBox`
- Purpose: numeric input with increment/decrement semantics.
- Key options: `value`, `range`, `step`.
- Common APIs: `Ui::set_value(...)`, `Ui::set_range(...)`, `Ui::set_step(...)`.
- Events: `UiEvent::ValueChanged` (user stepper clicks or typed input; programmatic `Ui::set_value` is silent).
- Example: [gui_widget_spin_box.rs](../../apps/native-gui-examples/examples/gui_widget_spin_box.rs)

**Code example**

```rust
# use native_gui::prelude::*;
# use native_gui::*;
# fn main() -> GuiResult<()> {
# let mut ui = Ui::new(MockBackend::default());
# let window = ui.create(WidgetKind::Window, Some("Demo"))?;
let retries = ui.create(WidgetKind::SpinBox, None)?;
ui.set_range(retries, 1, 10)?;
ui.set_step(retries, 1)?;
ui.set_value(retries, 3)?;
ui.attach(window, retries)?;

# let event = UiEvent::ValueChanged { widget_id: retries, value: 4 };
match event {
    UiEvent::ValueChanged { widget_id, value } if widget_id == retries => {
        println!("retry count: {value}");
    }
    _ => {}
}
# Ok(())
# }
```

| Windows · Win32 | Linux · GTK4 | macOS · Cocoa | Web · WASM | TUI · Cell Grid |
|---|---|---|---|---|
| [<img src="../screenshots/windows/widgets/gui_widget_spin_box.png" alt="Win32 numeric entry with increment and decrement controls" width="180">](../screenshots/windows/widgets/gui_widget_spin_box.png) | [<img src="../screenshots/linux/widgets/gui_widget_spin_box.png" alt="GTK4 numeric entry with increment and decrement controls" width="180">](../screenshots/linux/widgets/gui_widget_spin_box.png) | [<img src="../screenshots/macos/widgets/gui_widget_spin_box.png" alt="Cocoa numeric entry with increment and decrement controls" width="180">](../screenshots/macos/widgets/gui_widget_spin_box.png) | [<img src="../screenshots/web/widgets/gui_widget_spin_box.png" alt="Web gui_widget_spin_box example" width="180">](../screenshots/web/widgets/gui_widget_spin_box.png) | [<img src="../screenshots/tui/widgets/gui_widget_spin_box.png" alt="TUI gui_widget_spin_box example" width="180">](../screenshots/tui/widgets/gui_widget_spin_box.png) |

*Preview: Numeric entry and stepping (Windows Win32, Linux GTK4, macOS Cocoa, Web WASM, and TUI; `gui_widget_spin_box`).*

### Separator

- Kind: `WidgetKind::Separator`
- Purpose: visual divider between sections.
- Key options: `size`, `position`, `background_color`.
- Common APIs: standard sizing/positioning.
- Events: none separator-specific.
- Example: [gui_widget_separator.rs](../../apps/native-gui-examples/examples/gui_widget_separator.rs)

**Code example**

```rust
# use native_gui::prelude::*;
# use native_gui::*;
# fn main() -> GuiResult<()> {
# let mut ui = Ui::new(MockBackend::default());
# let window = ui.create(WidgetKind::Window, Some("Demo"))?;
let column = ui.create(WidgetKind::Container, None)?;
ui.set_container_direction(column, ContainerDirection::Vertical)?;
ui.set_container_gap(column, 8)?;
ui.attach(window, column)?;

let above = ui.create(WidgetKind::Label, Some("Account"))?;
let line = ui.create(WidgetKind::Separator, None)?;
let below = ui.create(WidgetKind::Label, Some("Privacy"))?;
for child in [above, line, below] {
    ui.attach(column, child)?;
}
# Ok(())
# }
```

| Windows · Win32 | Linux · GTK4 | macOS · Cocoa | Web · WASM | TUI · Cell Grid |
|---|---|---|---|---|
| [<img src="../screenshots/windows/widgets/gui_widget_separator.png" alt="Win32 separator dividing two sections" width="180">](../screenshots/windows/widgets/gui_widget_separator.png) | [<img src="../screenshots/linux/widgets/gui_widget_separator.png" alt="GTK4 separator dividing two sections" width="180">](../screenshots/linux/widgets/gui_widget_separator.png) | [<img src="../screenshots/macos/widgets/gui_widget_separator.png" alt="Cocoa separator dividing two sections" width="180">](../screenshots/macos/widgets/gui_widget_separator.png) | [<img src="../screenshots/web/widgets/gui_widget_separator.png" alt="Web gui_widget_separator example" width="180">](../screenshots/web/widgets/gui_widget_separator.png) | [<img src="../screenshots/tui/widgets/gui_widget_separator.png" alt="TUI gui_widget_separator example" width="180">](../screenshots/tui/widgets/gui_widget_separator.png) |

*Preview: A visual dividing rule (Windows Win32, Linux GTK4, macOS Cocoa, Web WASM, and TUI; `gui_widget_separator`).*

### GroupBox

- Kind: `WidgetKind::GroupBox`
- Purpose: framed container for related controls.
- Key options:
  - `text` (title)
  - `container_direction`
  - `container_scroll_vertical`, `container_scroll_horizontal`
  - `container_gap`, `container_padding` (uniform logical pixels, negatives clamp to 0)
- Common APIs:
  - `Ui::set_container_direction(...)`
  - `Ui::set_container_scroll(...)`
  - `Ui::set_container_gap(...)`
  - `Ui::set_container_padding(...)`
  - `Ui::attach(group_box, child)`
- Events: none group-box-specific.
- Example: [gui_widget_group_box.rs](../../apps/native-gui-examples/examples/gui_widget_group_box.rs)

**Code example**

```rust
# use native_gui::prelude::*;
# use native_gui::*;
# fn main() -> GuiResult<()> {
# let mut ui = Ui::new(MockBackend::default());
# let window = ui.create(WidgetKind::Window, Some("Demo"))?;
let group = ui.create(WidgetKind::GroupBox, Some("Notifications"))?;
ui.set_container_direction(group, ContainerDirection::Vertical)?;
ui.set_container_padding(group, 12)?;
ui.set_container_gap(group, 6)?;
ui.attach(window, group)?;

let email = ui.create(WidgetKind::Checkbox, Some("Email me about replies"))?;
let sound = ui.create(WidgetKind::Checkbox, Some("Play a sound"))?;
ui.attach(group, email)?;
ui.attach(group, sound)?;
# Ok(())
# }
```

| Windows · Win32 | Linux · GTK4 | macOS · Cocoa | Web · WASM | TUI · Cell Grid |
|---|---|---|---|---|
| [<img src="../screenshots/windows/widgets/gui_widget_group_box.png" alt="Win32 titled frame around grouped controls" width="180">](../screenshots/windows/widgets/gui_widget_group_box.png) | [<img src="../screenshots/linux/widgets/gui_widget_group_box.png" alt="GTK4 titled frame around grouped controls" width="180">](../screenshots/linux/widgets/gui_widget_group_box.png) | [<img src="../screenshots/macos/widgets/gui_widget_group_box.png" alt="Cocoa titled frame around grouped controls" width="180">](../screenshots/macos/widgets/gui_widget_group_box.png) | [<img src="../screenshots/web/widgets/gui_widget_group_box.png" alt="Web gui_widget_group_box example" width="180">](../screenshots/web/widgets/gui_widget_group_box.png) | [<img src="../screenshots/tui/widgets/gui_widget_group_box.png" alt="TUI gui_widget_group_box example" width="180">](../screenshots/tui/widgets/gui_widget_group_box.png) |

*Preview: A titled group (Windows Win32, Linux GTK4, macOS Cocoa, Web WASM, and TUI; `gui_widget_group_box`).*

### Tabs

- Kind: `WidgetKind::Tabs`
- Purpose: multi-page content host.
- Key options:
  - `selected_index`
  - `tab_items` (page labels; set at runtime with `Ui::set_tab_items`).
- Common APIs:
  - `Ui::set_selected_index(...)` — an index at or past the last attached page is ignored on every lane (GTK `set_current_page`, Win32 `TCM_SETCURSEL`, Cocoa `selectTabViewItemAtIndex:`, which AppKit would otherwise raise `NSRangeException` for); attach the page before selecting it
  - `Ui::set_tab_items(tabs, &labels)` — labels follow attached pages in attach order
  - `Ui::attach(tabs, child_page_widget)`
  - `Ui::min_tabs_height(tabs)` / `Ui::tabs_min_height(tabs)` — resolves the dynamic minimum height floor for the tab strip
- Layout & natural sizing:
  - Dynamic DPI/typography-aware natural height resolution: `min_tabs_height` queries the active backend via `backend.natural_size(id)`, dynamically honoring platform typography metrics, font scaling, and display density for native tab bars (e.g. GTK header bars, Win32 tab controls, Cocoa segmented controls).
  - Fallback floor: When the backend reports no natural measurement or returns zero (e.g. childless tabs or headless Mock), the tab strip enforces a 30.0pt minimum height floor (`MIN_TABS_HEIGHT`) preventing empty tab pages from collapsing the tab bar to zero height or distorting downstream layout. Updating tab labels via `Ui::set_tab_items` triggers layout invalidation to re-evaluate dynamic tab strip bounds.
- Events: `UiEvent::SelectionChanged`.
- Example: [gui_widget_tabs.rs](../../apps/native-gui-examples/examples/gui_widget_tabs.rs)

**Code example**

```rust
# use native_gui::prelude::*;
# use native_gui::*;
# fn main() -> GuiResult<()> {
# let mut ui = Ui::new(MockBackend::default());
# let window = ui.create(WidgetKind::Window, Some("Demo"))?;
let tabs = ui.create(WidgetKind::Tabs, None)?;
ui.attach(window, tabs)?;

// Each attached child is one page, in attach order.
let general = ui.create(WidgetKind::Container, None)?;
let advanced = ui.create(WidgetKind::Container, None)?;
ui.attach(tabs, general)?;
ui.attach(tabs, advanced)?;
ui.set_tab_items(tabs, &["General".to_owned(), "Advanced".to_owned()])?;
ui.set_selected_index(tabs, 0)?;

# let event = UiEvent::SelectionChanged { widget_id: tabs, selected: Some("Advanced".into()), index: Some(1) };
match event {
    UiEvent::SelectionChanged { widget_id, index: Some(page), .. } if widget_id == tabs => {
        println!("showing page {page}");
    }
    _ => {}
}
# Ok(())
# }
```

| Windows · Win32 | Linux · GTK4 | macOS · Cocoa | Web · WASM | TUI · Cell Grid |
|---|---|---|---|---|
| [<img src="../screenshots/windows/widgets/gui_widget_tabs.png" alt="Win32 two-tab window showing the first page" width="180">](../screenshots/windows/widgets/gui_widget_tabs.png) | [<img src="../screenshots/linux/widgets/gui_widget_tabs.png" alt="GTK4 two-tab window showing the first page" width="180">](../screenshots/linux/widgets/gui_widget_tabs.png) | [<img src="../screenshots/macos/widgets/gui_widget_tabs.png" alt="Cocoa two-tab window showing the first page" width="180">](../screenshots/macos/widgets/gui_widget_tabs.png) | [<img src="../screenshots/web/widgets/gui_widget_tabs.png" alt="Web gui_widget_tabs example" width="180">](../screenshots/web/widgets/gui_widget_tabs.png) | [<img src="../screenshots/tui/widgets/gui_widget_tabs.png" alt="TUI gui_widget_tabs example" width="180">](../screenshots/tui/widgets/gui_widget_tabs.png) |

*Preview: A tab strip and its selected page (Windows Win32, Linux GTK4, macOS Cocoa, Web WASM, and TUI; `gui_widget_tabs`).*

### Image

- Kind: `WidgetKind::Image`
- Purpose: render image/media source by path/URI depending on backend support.
- Key options: `image_source`, `image_fit` (`ImageFit::{Contain, Cover, Fill, None}`; `Contain` is the default).
- Common APIs: `Ui::set_image_source(...)`, `Ui::set_image_fit(...)`.
- Events: `UiEvent::Clicked` on single click and `UiEvent::Activated { index: None }` on double click; `Enter`/`Space` activates a focused image.
- Fit: `Contain`/`Cover`/`Fill`/`None` map natively on Win32, Cocoa, and Web; GTK4 maps `Contain`/`Cover`/`Fill` natively (`gtk::ContentFit`) and returns a typed `UnsupportedCapability("image_fit_none")` for `ImageFit::None`.
- Focus: not focusable by default; a tile opts in with `Ui::set_focusable(...)` so grids are keyboard-reachable while decorative images stay out of the tab order.
- Example: [gui_widget_image.rs](../../apps/native-gui-examples/examples/gui_widget_image.rs)

**Code example**

```rust
# use native_gui::prelude::*;
# use native_gui::*;
# fn main() -> GuiResult<()> {
# let mut ui = Ui::new(MockBackend::default());
# let window = ui.create(WidgetKind::Window, Some("Demo"))?;
let logo = ui.create(WidgetKind::Image, None)?;
ui.set_image_source(logo, "assets/logo.png")?;
ui.set_image_fit(logo, ImageFit::Contain)?;
ui.set_min_size(logo, 320, 200)?;
ui.attach(window, logo)?;

# let event = UiEvent::Activated { widget_id: logo, index: None };
match event {
    UiEvent::Activated { widget_id, .. } if widget_id == logo => {
        // Double-click: open the full-size image.
    }
    _ => {}
}
# Ok(())
# }
```

| Windows · Win32 | Linux · GTK4 | macOS · Cocoa | Web · WASM | TUI · Cell Grid |
|---|---|---|---|---|
| [<img src="../screenshots/windows/widgets/gui_widget_image.png" alt="Win32 image display example" width="180">](../screenshots/windows/widgets/gui_widget_image.png) | [<img src="../screenshots/linux/widgets/gui_widget_image.png" alt="GTK4 image display example" width="180">](../screenshots/linux/widgets/gui_widget_image.png) | [<img src="../screenshots/macos/widgets/gui_widget_image.png" alt="Cocoa image display example" width="180">](../screenshots/macos/widgets/gui_widget_image.png) | [<img src="../screenshots/web/widgets/gui_widget_image.png" alt="Web gui_widget_image example" width="180">](../screenshots/web/widgets/gui_widget_image.png) | [<img src="../screenshots/tui/widgets/gui_widget_image.png" alt="TUI gui_widget_image example" width="180">](../screenshots/tui/widgets/gui_widget_image.png) |

*Preview: An image source rendered in a native widget (Windows Win32, Linux GTK4, macOS Cocoa, Web WASM, and TUI; `gui_widget_image`).*

### DatePicker

- Kind: `WidgetKind::DatePicker`
- Purpose: date input (shared API uses ISO date string).
- Key options: `date_value` (`YYYY-MM-DD`).
- Common APIs: `Ui::set_date_value(...)`.
- Events: `UiEvent::DateChanged`.
- Example: [gui_widget_date_picker.rs](../../apps/native-gui-examples/examples/gui_widget_date_picker.rs)

**Code example**

```rust
# use native_gui::prelude::*;
# use native_gui::*;
# fn main() -> GuiResult<()> {
# let mut ui = Ui::new(MockBackend::default());
# let window = ui.create(WidgetKind::Window, Some("Demo"))?;
let due = ui.create(WidgetKind::DatePicker, None)?;
ui.set_date_value(due, "2026-03-06")?; // ISO 8601, YYYY-MM-DD
ui.attach(window, due)?;

# let event = UiEvent::DateChanged { widget_id: due, iso_date: "2026-03-09".into() };
match event {
    UiEvent::DateChanged { widget_id, iso_date } if widget_id == due => {
        println!("due on {iso_date}");
    }
    _ => {}
}
# Ok(())
# }
```

| Windows · Win32 | Linux · GTK4 | macOS · Cocoa | Web · WASM | TUI · Cell Grid |
|---|---|---|---|---|
| [<img src="../screenshots/windows/widgets/gui_widget_date_picker.png" alt="Win32 date-entry example" width="180">](../screenshots/windows/widgets/gui_widget_date_picker.png) | [<img src="../screenshots/linux/widgets/gui_widget_date_picker.png" alt="GTK4 date-entry example" width="180">](../screenshots/linux/widgets/gui_widget_date_picker.png) | [<img src="../screenshots/macos/widgets/gui_widget_date_picker.png" alt="Cocoa date-entry example" width="180">](../screenshots/macos/widgets/gui_widget_date_picker.png) | [<img src="../screenshots/web/widgets/gui_widget_date_picker.png" alt="Web gui_widget_date_picker example" width="180">](../screenshots/web/widgets/gui_widget_date_picker.png) | [<img src="../screenshots/tui/widgets/gui_widget_date_picker.png" alt="TUI gui_widget_date_picker example" width="180">](../screenshots/tui/widgets/gui_widget_date_picker.png) |

*Preview: Date entry (Windows Win32, Linux GTK4, macOS Cocoa, Web WASM, and TUI; `gui_widget_date_picker`).*

### Calendar

- Kind: `WidgetKind::Calendar`
- Purpose: calendar-view date selection, distinct from the ISO-string
  [DatePicker](#datepicker).
- Key options: `calendar_selected_dates` (`Vec<CalendarDate>`),
  `calendar_min_date`, `calendar_max_date`, `calendar_first_day_of_week`
  (`LocaleDefault`/`Sunday`/`Monday`), and `calendar_selection_mode`
  (`Single`/`Range`/`Multiple`).
- Common APIs: `Ui::set_calendar_selected_dates(...)`,
  `Ui::set_calendar_bounds(...)`, `Ui::set_calendar_first_day_of_week(...)`,
  `Ui::set_calendar_selection_mode(...)`.
- Validation: date and bounds setters reject invalid Gregorian dates;
  bounds also reject a minimum after the maximum. Changing selection mode
  clears the shared selected-date list.
- Event vocabulary: `UiEvent::CalendarDateSelected { date, selected_dates, .. }`
  and `UiEvent::CalendarMonthChanged { year, month, .. }`. Native event wiring
  and option support must be verified per lane, not inferred from these variants.
- Status: the shared model and Mock behavior cover the full calendar contract.
  Win32 maps native `MONTHCAL_CLASSW` controls (SysMonthCal32) supporting
  single date selection, bounds, first day of week, and month change events.
  GTK maps `GtkCalendar` supporting single-date selection and date events.
  Cocoa maps graphical `NSDatePicker` supporting single selected date,
  selectable bounds, and weekday conventions.
- Sources: [calendar model](../../crates/native-gui-core/src/widgets.rs),
  [shared setters](../../crates/native-gui-core/src/ui.rs), [event definitions](../../crates/native-gui-core/src/events.rs).
- Example: [Calendar widget example](../../apps/native-gui-examples/examples/gui_widget_calendar.rs)
  exercises single-date selection and reports explicitly unsupported optional
  settings. The
  [Calendar Planner](../../apps/native-gui-examples/examples/gui_calendar_planner.rs) uses `DatePicker`
  and collections; it is not evidence for `WidgetKind::Calendar`.

**Code example**

```rust
# use native_gui::prelude::*;
# use native_gui::*;
# fn main() -> GuiResult<()> {
# let mut ui = Ui::new(MockBackend::default());
# let window = ui.create(WidgetKind::Window, Some("Demo"))?;
let calendar = ui.create_with(WidgetKind::Calendar, |spec| {
    spec.calendar_selected_dates = vec![CalendarDate::new(2026, 10, 3)];
})?;
ui.set_calendar_bounds(
    calendar,
    Some(CalendarDate::new(2026, 1, 1)),
    Some(CalendarDate::new(2026, 12, 31)),
)?;
ui.set_calendar_first_day_of_week(calendar, CalendarFirstDayOfWeek::Monday)?;
ui.attach(window, calendar)?;

# let event = UiEvent::CalendarDateSelected { widget_id: calendar, date: CalendarDate::new(2026, 10, 9), selected_dates: vec![CalendarDate::new(2026, 10, 9)] };
match event {
    UiEvent::CalendarDateSelected { widget_id, date, .. } if widget_id == calendar => {
        println!("picked {:04}-{:02}-{:02}", date.year, date.month, date.day);
    }
    _ => {}
}
# Ok(())
# }
```

| Windows · Win32 | Linux · GTK4 | macOS · Cocoa | Web · WASM | TUI · Cell Grid |
|---|---|---|---|---|
| [<img src="../screenshots/windows/widgets/gui_widget_calendar.png" alt="Win32 calendar widget example" width="180">](../screenshots/windows/widgets/gui_widget_calendar.png) | [<img src="../screenshots/linux/widgets/gui_widget_calendar.png" alt="GTK4 calendar widget example" width="180">](../screenshots/linux/widgets/gui_widget_calendar.png) | [<img src="../screenshots/macos/widgets/gui_widget_calendar.png" alt="Cocoa calendar widget example" width="180">](../screenshots/macos/widgets/gui_widget_calendar.png) | [<img src="../screenshots/web/widgets/gui_widget_calendar.png" alt="Web gui_widget_calendar example" width="180">](../screenshots/web/widgets/gui_widget_calendar.png) | [<img src="../screenshots/tui/widgets/gui_widget_calendar.png" alt="TUI gui_widget_calendar example" width="180">](../screenshots/tui/widgets/gui_widget_calendar.png) |

*Preview: Month calendar grid and date selection (Windows Win32, Linux GTK4, macOS Cocoa, Web WASM, and TUI; `gui_widget_calendar`).*

### LinkLabel

- Kind: `WidgetKind::LinkLabel`
- Purpose: clickable hyperlink label/button.
- Key options:
  - `text` (display label)
  - `link_url` (target URL)
- Common APIs: `Ui::set_link_url(...)`, `Ui::set_text(...)`.
- Events: `UiEvent::LinkActivated`.
- Cocoa clicks also ask `NSWorkspace` to open the configured URL with the default
  application; a launch failure is logged and `LinkActivated` is still emitted.
- Example: [gui_widget_link_label.rs](../../apps/native-gui-examples/examples/gui_widget_link_label.rs)

**Code example**

```rust
# use native_gui::prelude::*;
# use native_gui::*;
# fn main() -> GuiResult<()> {
# let mut ui = Ui::new(MockBackend::default());
# let window = ui.create(WidgetKind::Window, Some("Demo"))?;
let docs = ui.create(WidgetKind::LinkLabel, Some("Read the documentation"))?;
ui.set_link_url(docs, "https://example.com/docs")?;
ui.attach(window, docs)?;

# let event = UiEvent::LinkActivated { widget_id: docs, url: "https://example.com/docs".into() };
match event {
    UiEvent::LinkActivated { widget_id, url } if widget_id == docs => {
        println!("open {url}");
    }
    _ => {}
}
# Ok(())
# }
```

| Windows · Win32 | Linux · GTK4 | macOS · Cocoa | Web · WASM | TUI · Cell Grid |
|---|---|---|---|---|
| [<img src="../screenshots/windows/widgets/gui_widget_link_label.png" alt="Win32 clickable hyperlink label" width="180">](../screenshots/windows/widgets/gui_widget_link_label.png) | [<img src="../screenshots/linux/widgets/gui_widget_link_label.png" alt="GTK4 clickable hyperlink label" width="180">](../screenshots/linux/widgets/gui_widget_link_label.png) | [<img src="../screenshots/macos/widgets/gui_widget_link_label.png" alt="Cocoa clickable hyperlink label" width="180">](../screenshots/macos/widgets/gui_widget_link_label.png) | [<img src="../screenshots/web/widgets/gui_widget_link_label.png" alt="Web gui_widget_link_label example" width="180">](../screenshots/web/widgets/gui_widget_link_label.png) | [<img src="../screenshots/tui/widgets/gui_widget_link_label.png" alt="TUI gui_widget_link_label example" width="180">](../screenshots/tui/widgets/gui_widget_link_label.png) |

*Preview: A link affordance (Windows Win32, Linux GTK4, macOS Cocoa, Web WASM, and TUI; `gui_widget_link_label`).*

### ListView

- Kind: `WidgetKind::ListView`
- Purpose: selectable items. The single-column form takes one string per row
  (`data_list_items`); the column model adds column headers plus aligned row cells
  through `list_columns`/`list_rows`, and an empty column list returns the widget to
  the single-column form. The backend notes below describe how each native mapping follows.
- Key options:
  - `data_list_items` (one string per row; the single-column contract)
  - `list_columns` (`ColumnSpec` headers with an optional preferred width)
  - `list_rows` (cell text aligned to the columns; missing trailing cells render empty, cells
    beyond the column count are ignored)
  - `selected_index`, `selected_indices` (multi-select)
- Common APIs:
  - `Ui::set_data_list_items(...)`
  - `Ui::set_row_icons(...)` — per-row `IconRole` images (an empty slice clears them)
  - `Ui::set_rows_keyed(...)` (keyed updates: `RowSet`/`RowKey` diffing, selection tracking, and in-place patches returning `RowDelta`)
  - `Ui::rows_end_visible(...)` (follow-tail check: whether the last row is inside the viewport)
  - `Ui::set_list_columns(...)`, `Ui::set_list_rows(...)`
  - `Ui::set_selected_index(...)`, `Ui::set_selected_indices(...)`, `Ui::clear_selection(...)`
  - `Ui::copy_to_clipboard(...)`, `Ui::paste_from_clipboard(...)`
- Events: `UiEvent::SelectionChanged`, `UiEvent::MultiSelectionChanged` (user selection; programmatic selection setters are silent), `UiEvent::Activated` (double-click).
- Follow-tail semantics: an empty row widget returns `false`; otherwise the last row is visible when it intersects the native viewport. Backends without a scroll mapping return `GuiError::UnsupportedCapability`. `set_rows_keyed` returns native anchor-restoration errors instead of hiding them; the keyed model reflects rows already applied.
- Backend coverage: Mock/GTK/Win32 render the rows natively (Win32 `LISTBOX`, GTK `gtk::ListBox`); Cocoa maps the list to a single-column `NSTableView` in an `NSScrollView` with the `NativeGuiTableBridge` data source/delegate (captured examples in the [gallery](../screenshot-gallery.md); runtime evidence in [Cocoa contracts](../../crates/native-gui/tests/cocoa_contracts.rs)). Cocoa: when `list_columns` is non-empty the same `NSTableView` renders the shared column model — one `NSTableColumn` per `ColumnSpec` (identifier `colN`, title through the header view, `ColumnSpec::width` honoured), cell text from `list_rows`, selection/multi-select/`Activated` unchanged — compile-verified off-Mac, runtime Mac-gated; an empty column list keeps the shipped single-column look. GTK: the columned contract is composed inside the shipped `gtk::ListBox` - one row per record (so row indexes stay data-row indexes for selection, keyed applies, and the scroll anchor), one cell label per column joined to per-column `GtkSizeGroup`s, and a header strip above the first row; an empty column list returns the widget to the single-column label contract. Win32: a non-empty column list swaps the control to a report-mode `SysListView32` - one header per `ColumnSpec` at its DPI-scaled width (a `None` width takes the lane's 120-logical default), one `LVM_SETITEMTEXTW` cell per row/column, `LVS_EX_FULLROWSELECT`, item-state selection with `WM_NOTIFY` selection/activation translated onto the same `UiEvent` shapes, and the control class swapped back to the shipped `LISTBOX` when the column list empties. Win32: the keyed capabilities (`clear_selection`, `visible_anchor`/`scroll_to_row`, and in-place row patches on same-length applies) are native on both `ListView` control modes - the shared `LISTBOX` mapping and the report-mode view. GTK: the keyed capabilities are native too - population splices the rendered rows (prefix/suffix runs, in-place middle rewrite) instead of rebuilding, `clear_selection` clears through `ListBox::unselect_all`, and `visible_anchor`/`scroll_to_row` map the nearest `GtkScrolledWindow`'s vertical adjustment to the topmost visible row and re-anchor through it (no scroller, no anchor).
- Examples: [gui_widget_list_view.rs](../../apps/native-gui-examples/examples/gui_widget_list_view.rs);
  [mock_widget_list_view.rs](../../apps/native-gui-examples/examples/mock_widget_list_view.rs) (headless
  column model, ragged rows, and selection);
  [gui_file_manager.rs](../../apps/native-gui-examples/examples/gui_file_manager.rs) (keyed file listing).

**Code example**

```rust
# use native_gui::prelude::*;
# use native_gui::*;
# fn main() -> GuiResult<()> {
# let mut ui = Ui::new(MockBackend::default());
# let window = ui.create(WidgetKind::Window, Some("Demo"))?;
let files = ui.create(WidgetKind::ListView, None)?;
ui.set_list_columns(
    files,
    &[ColumnSpec::new("Name").with_width(180), ColumnSpec::new("Size")],
)?;
ui.set_list_rows(
    files,
    &[
        vec!["notes.txt".to_owned(), "2 KB".to_owned()],
        vec!["photo.png".to_owned(), "1.4 MB".to_owned()],
    ],
)?;
ui.attach(window, files)?;

# let event = UiEvent::Activated { widget_id: files, index: Some(1) };
match event {
    UiEvent::SelectionChanged { widget_id, index, .. } if widget_id == files => {
        println!("selected row {index:?}");
    }
    UiEvent::Activated { widget_id, index: Some(row) } if widget_id == files => {
        println!("open row {row}");
    }
    _ => {}
}
# Ok(())
# }
```

| Windows · Win32 | Linux · GTK4 | macOS · Cocoa | Web · WASM | TUI · Cell Grid |
|---|---|---|---|---|
| [<img src="../screenshots/windows/widgets/gui_widget_list_view.png" alt="Win32 selectable list-view example" width="180">](../screenshots/windows/widgets/gui_widget_list_view.png) | [<img src="../screenshots/linux/widgets/gui_widget_list_view.png" alt="GTK4 selectable list-view example" width="180">](../screenshots/linux/widgets/gui_widget_list_view.png) | [<img src="../screenshots/macos/widgets/gui_widget_list_view.png" alt="Cocoa selectable list-view example" width="180">](../screenshots/macos/widgets/gui_widget_list_view.png) | [<img src="../screenshots/web/widgets/gui_widget_list_view.png" alt="Web gui_widget_list_view example" width="180">](../screenshots/web/widgets/gui_widget_list_view.png) | [<img src="../screenshots/tui/widgets/gui_widget_list_view.png" alt="TUI gui_widget_list_view example" width="180">](../screenshots/tui/widgets/gui_widget_list_view.png) |

*Preview: A selectable list (Windows Win32, Linux GTK4, macOS Cocoa, Web WASM, and TUI; `gui_widget_list_view`).
The capture illustrates the example's state, not every column mode.*

### TreeView

- Kind: `WidgetKind::TreeView`
- Purpose: hierarchical/tree-like content. First cut renders the tree as selectable indented rows (single-select); expansion is app-driven by re-populating the items.
- Key options:
  - `tree_items` (`TreeItem { label, children }`)
- Common APIs:
  - `Ui::set_tree_items(...)`
- Events: `UiEvent::SelectionChanged` with `index` (row position) and `selected` (row text); `UiEvent::MultiSelectionChanged` for user multi-selection (programmatic selection setters are silent); `UiEvent::Activated` (double-click).
- Backend coverage: Mock/GTK/Win32 render the tree as indented rows; Cocoa maps it to an `NSOutlineView` (real hierarchy, expanded on load, `NativeGuiTableBridge` data source/delegate — captured examples in the [gallery](../screenshot-gallery.md); runtime evidence in [Cocoa contracts](../../crates/native-gui/tests/cocoa_contracts.rs)). Expansion events are not part of the shared contract yet. Cocoa: The enclosing `NSScrollView` configures native `NSBezelBorder` border framing, giving the hierarchical outline view a defined native recessed boundary that prevents white-on-white boundary clipping against current macOS window backgrounds.
- Example: [gui_widget_tree_view.rs](../../apps/native-gui-examples/examples/gui_widget_tree_view.rs)

**Code example**

```rust
# use native_gui::prelude::*;
# use native_gui::*;
# fn main() -> GuiResult<()> {
# let mut ui = Ui::new(MockBackend::default());
# let window = ui.create(WidgetKind::Window, Some("Demo"))?;
let tree = ui.create(WidgetKind::TreeView, None)?;
ui.set_tree_items(
    tree,
    &[TreeItem::new("src")
        .with_child(TreeItem::new("main.rs"))
        .with_child(TreeItem::new("lib.rs"))],
)?;
ui.attach(window, tree)?;

# let event = UiEvent::SelectionChanged { widget_id: tree, selected: Some("main.rs".into()), index: Some(1) };
match event {
    UiEvent::SelectionChanged { widget_id, selected: Some(label), .. } if widget_id == tree => {
        println!("selected {label}");
    }
    _ => {}
}
# Ok(())
# }
```

| Windows · Win32 | Linux · GTK4 | macOS · Cocoa | Web · WASM | TUI · Cell Grid |
|---|---|---|---|---|
| [<img src="../screenshots/windows/widgets/gui_widget_tree_view.png" alt="Win32 tree rendered as indented Root, Child A, and Child B rows" width="180">](../screenshots/windows/widgets/gui_widget_tree_view.png) | [<img src="../screenshots/linux/widgets/gui_widget_tree_view.png" alt="GTK4 tree rendered as indented Root, Child A, and Child B rows" width="180">](../screenshots/linux/widgets/gui_widget_tree_view.png) | [<img src="../screenshots/macos/widgets/gui_widget_tree_view.png" alt="Cocoa tree rendered as indented Root, Child A, and Child B rows" width="180">](../screenshots/macos/widgets/gui_widget_tree_view.png) | [<img src="../screenshots/web/widgets/gui_widget_tree_view.png" alt="Web gui_widget_tree_view example" width="180">](../screenshots/web/widgets/gui_widget_tree_view.png) | [<img src="../screenshots/tui/widgets/gui_widget_tree_view.png" alt="TUI gui_widget_tree_view example" width="180">](../screenshots/tui/widgets/gui_widget_tree_view.png) |

*Preview: The indented-row tree contract (Windows Win32, Linux GTK4, macOS Cocoa, Web WASM, and TUI; `gui_widget_tree_view`).
Native expand/collapse affordances differ by backend.*

### SplitPane

- Kind: `WidgetKind::SplitPane`
- Purpose: two-pane split container.
- Key options:
  - `container_direction`
  - optional metadata `split_ratio` (`0..=100`)
- Behavior: when `container_direction` is unset, GTK4 and Win32 lay the panes
  side by side (`Horizontal`); pass `ContainerDirection::Vertical` to stack
  them. `split_ratio` (`0..=100`, creation-time via `WidgetSpec`/`create_with`)
  gives the first pane that share of the split pane's own main axis; an unset
  ratio opens at 50% (GTK4 and Win32). Children with an explicit
  `set_position` keep their pinned location.
- Common APIs:
  - `Ui::set_container_direction(...)`
  - `Ui::attach(split_pane, child)` (first attached child becomes one pane, second child becomes other pane).
- Events: `SplitPaneMoved { widget_id, position }` across Mock, Win32, GTK4, and Cocoa when the splitter divider moves.
- Example: [gui_widget_split_pane.rs](../../apps/native-gui-examples/examples/gui_widget_split_pane.rs)

**Code example**

```rust
# use native_gui::prelude::*;
# use native_gui::*;
# fn main() -> GuiResult<()> {
# let mut ui = Ui::new(MockBackend::default());
# let window = ui.create(WidgetKind::Window, Some("Demo"))?;
let split = ui.create(WidgetKind::SplitPane, None)?;
ui.set_container_direction(split, ContainerDirection::Horizontal)?;
ui.attach(window, split)?;

// The first two children become the two panes.
let sidebar = ui.create(WidgetKind::TreeView, None)?;
let editor = ui.create(WidgetKind::TextArea, None)?;
ui.attach(split, sidebar)?;
ui.attach(split, editor)?;
ui.set_flex_grow(editor, 1.0)?;

# let event = UiEvent::SplitPaneMoved { widget_id: split, position: 220, extent: 640 };
match event {
    UiEvent::SplitPaneMoved { widget_id, position, .. } if widget_id == split => {
        println!("divider at {position}px"); // store it to restore the layout later
    }
    _ => {}
}
# Ok(())
# }
```

| Windows · Win32 | Linux · GTK4 | macOS · Cocoa | Web · WASM | TUI · Cell Grid |
|---|---|---|---|---|
| [<img src="../screenshots/windows/widgets/gui_widget_split_pane.png" alt="Win32 split-pane layout with two visible panes" width="180">](../screenshots/windows/widgets/gui_widget_split_pane.png) | [<img src="../screenshots/linux/widgets/gui_widget_split_pane.png" alt="GTK4 split-pane layout with two visible panes" width="180">](../screenshots/linux/widgets/gui_widget_split_pane.png) | [<img src="../screenshots/macos/widgets/gui_widget_split_pane.png" alt="Cocoa split-pane layout with two visible panes" width="180">](../screenshots/macos/widgets/gui_widget_split_pane.png) | [<img src="../screenshots/web/widgets/gui_widget_split_pane.png" alt="Web gui_widget_split_pane example" width="180">](../screenshots/web/widgets/gui_widget_split_pane.png) | [<img src="../screenshots/tui/widgets/gui_widget_split_pane.png" alt="TUI gui_widget_split_pane example" width="180">](../screenshots/tui/widgets/gui_widget_split_pane.png) |

*Preview: Two panes in one container (Windows Win32, Linux GTK4, macOS Cocoa, Web WASM, and TUI; `gui_widget_split_pane`).*

### FileChooserDialog

- Kind: `WidgetKind::FileChooserDialog`
- Purpose: open native system file picker from a widget button.
- Key options: `text` (button label), `size`, `file_chooser_mode` (`FileChooserMode::{OpenFile, PickFolder}`; `OpenFile` is the default), `icon` (optional `IconRole`, e.g. `IconRole::Open`/`IconRole::Folder`).
- Common APIs: `Ui::set_text(...)`, `Ui::set_file_chooser_mode(...)`, `Ui::set_icon(...)` (same contract as `Button`).
- Events: `UiEvent::SelectionChanged` (`Some(path)` on choose, `None` on cancel).
- Function-style alternative: `Ui::show_file_dialog(FileDialog::open() / open_multiple() / save() / pick_folder())`
  supports a title, file-type filters, a suggested file name and a starting
  folder, and doesn't need a widget. The answer arrives as
  `UiEvent::FileDialogResponse { token, paths }`, where empty `paths` means
  cancelled. It is supported on GTK and Mock (`MockBackend::inject_file_dialog_result`
  answers it in tests); other lanes return `UnsupportedCapability("file_dialog")`.
- Mode: `PickFolder` maps to GTK `FileDialog::select_folder` (with `open` for `OpenFile`), Win32 `SHBrowseForFolderW` (classic-dialog fallback when COM initialization fails), and Cocoa `NSOpenPanel.canChooseDirectories`; a backend without a folder picker returns the typed `UnsupportedCapability("file_chooser_pick_folder")`.
- Example: [gui_widget_file_chooser_dialog.rs](../../apps/native-gui-examples/examples/gui_widget_file_chooser_dialog.rs)

**Code example**

```rust
# use native_gui::prelude::*;
# use native_gui::*;
# fn main() -> GuiResult<()> {
# let mut ui = Ui::new(MockBackend::default());
# let window = ui.create(WidgetKind::Window, Some("Demo"))?;
let open = ui.create(WidgetKind::FileChooserDialog, Some("Open…"))?;
ui.set_file_chooser_mode(open, FileChooserMode::OpenFile)?;
ui.set_icon(open, Some(IconRole::Open))?;
ui.attach(window, open)?;

# let event = UiEvent::SelectionChanged { widget_id: open, selected: Some("/tmp/notes.txt".into()), index: None };
match event {
    UiEvent::SelectionChanged { widget_id, selected, .. } if widget_id == open => {
        match selected {
            Some(path) => println!("open {path}"),
            None => println!("cancelled"),
        }
    }
    _ => {}
}
# Ok(())
# }
```

| Windows · Win32 | Linux · GTK4 | macOS · Cocoa | Web · WASM | TUI · Cell Grid |
|---|---|---|---|---|
| [<img src="../screenshots/windows/widgets/gui_widget_file_chooser_dialog.png" alt="Win32 file-chooser example capture" width="180">](../screenshots/windows/widgets/gui_widget_file_chooser_dialog.png) | [<img src="../screenshots/linux/widgets/gui_widget_file_chooser_dialog.png" alt="GTK4 file-chooser example capture" width="180">](../screenshots/linux/widgets/gui_widget_file_chooser_dialog.png) | [<img src="../screenshots/macos/widgets/gui_widget_file_chooser_dialog.png" alt="Cocoa file-chooser example capture" width="180">](../screenshots/macos/widgets/gui_widget_file_chooser_dialog.png) | [<img src="../screenshots/web/widgets/gui_widget_file_chooser_dialog.png" alt="Web gui_widget_file_chooser_dialog example" width="180">](../screenshots/web/widgets/gui_widget_file_chooser_dialog.png) | [<img src="../screenshots/tui/widgets/gui_widget_file_chooser_dialog.png" alt="TUI gui_widget_file_chooser_dialog example" width="180">](../screenshots/tui/widgets/gui_widget_file_chooser_dialog.png) |

*Preview: The file-chooser example (Windows Win32, Linux GTK4, macOS Cocoa, Web WASM, and TUI; `gui_widget_file_chooser_dialog`).
Trigger-widget captures do not necessarily show the open modal picker.*

### AlertDialog

- Kind: `WidgetKind::AlertDialog`
- Purpose: native info/warning/error alert dialog trigger.
- Key options:
  - `text` (dialog message/button label semantics by backend)
  - `alert_level` (`Info`, `Warning`, `Error`, defaults to `Info`)
- Common APIs: `Ui::set_alert_level(...)`, `Ui::set_text(...)`.
- Events: no dedicated alert event; click triggers native dialog.
- GTK renders the severity level as the dialog heading (`Information`/`Warning`/`Error`) and the message as its body; Win32 keeps the native `MessageBoxW` icon.
- Example: [gui_widget_alert_dialog.rs](../../apps/native-gui-examples/examples/gui_widget_alert_dialog.rs)

**Code example**

```rust
# use native_gui::prelude::*;
# use native_gui::*;
# fn main() -> GuiResult<()> {
# let mut ui = Ui::new(MockBackend::default());
# let window = ui.create(WidgetKind::Window, Some("Demo"))?;
// Clicking the control shows the native alert with this message.
let alert = ui.create(WidgetKind::AlertDialog, Some("The file was changed on disk."))?;
ui.set_alert_level(alert, AlertLevel::Warning)?;
ui.attach(window, alert)?;
# Ok(())
# }
```

| Windows · Win32 | Linux · GTK4 | macOS · Cocoa | Web · WASM | TUI · Cell Grid |
|---|---|---|---|---|
| [<img src="../screenshots/windows/widgets/gui_widget_alert_dialog.png" alt="Win32 alert-dialog example capture" width="180">](../screenshots/windows/widgets/gui_widget_alert_dialog.png) | [<img src="../screenshots/linux/widgets/gui_widget_alert_dialog.png" alt="GTK4 alert-dialog example capture" width="180">](../screenshots/linux/widgets/gui_widget_alert_dialog.png) | [<img src="../screenshots/macos/widgets/gui_widget_alert_dialog.png" alt="Cocoa alert-dialog example capture" width="180">](../screenshots/macos/widgets/gui_widget_alert_dialog.png) | [<img src="../screenshots/web/widgets/gui_widget_alert_dialog.png" alt="Web gui_widget_alert_dialog example" width="180">](../screenshots/web/widgets/gui_widget_alert_dialog.png) | [<img src="../screenshots/tui/widgets/gui_widget_alert_dialog.png" alt="TUI gui_widget_alert_dialog example" width="180">](../screenshots/tui/widgets/gui_widget_alert_dialog.png) |

*Preview: The alert example (Windows Win32, Linux GTK4, macOS Cocoa, Web WASM, and TUI; `gui_widget_alert_dialog`).
The captured frame is not evidence of every severity or modal state.*

### ColorDialog

- Kind: `WidgetKind::ColorDialog`
- Purpose: portable RGBA color picker with an application-owned palette and preferences.
- Key options: `text` (button label), `color_dialog_data` (`ColorDialogData { initial, custom, full_mode, show_alpha }`, configurable through `Ui::create_with`, `WidgetSpec::with_color_dialog_data`, or `Ui::set_color_dialog_data`).
- Common APIs: `Ui::set_color_dialog_data(...)` (kind-guarded; the shared 16-entry `MAX_CUSTOM_COLORS` cap is enforced and a rejected update leaves the stored preferences untouched).
- Events: `UiEvent::ColorChanged { color }` — live preview while the dialog is open, capability-gated, so callers must restore their previous state if the final selection is a cancel; `UiEvent::ColorSelected { color: Option<Rgba> }` — exactly one per activation, `None` meaning cancelled. An accepted color refreshes the stored `initial` so reopening starts where the user finished.
- Status: the shared model, events, and deterministic Mock behaviour (including `MockBackend::inject_color_dialog_result`) are in place; Win32 `ChooseColorW` mapping is implemented with native modal integration; Cocoa maps the widget to a push button that opens the shared `NSColorPanel`: edits emit `ColorChanged` live (sRGB, alpha when `show_alpha`), and closing the panel emits exactly one `ColorSelected` — `Some(last color)` if the user changed anything, otherwise `None`, because AppKit's shared panel has no OK/Cancel buttons; GTK4 maps the widget to a button opening a modal `gtk::ColorDialog` (`choose_rgba` honoring `show_alpha`). The `gui_widget_color_dialog` example exercises the shared API with gallery captures across Win32, Cocoa, GTK4, Web, and TUI; `custom` palette and `full_mode` are not applied on Cocoa.
- Example: [gui_widget_color_dialog.rs](../../apps/native-gui-examples/examples/gui_widget_color_dialog.rs).

**Code example**

```rust
# use native_gui::prelude::*;
# use native_gui::*;
# fn main() -> GuiResult<()> {
# let mut ui = Ui::new(MockBackend::default());
# let window = ui.create(WidgetKind::Window, Some("Demo"))?;
let picker = ui.create(WidgetKind::ColorDialog, Some("Choose color…"))?;
ui.set_color_dialog_data(picker, ColorDialogData::new(Rgba::rgb(30, 120, 200)))?;
ui.attach(window, picker)?;

# let event = UiEvent::ColorSelected { widget_id: picker, color: Some(Rgba::rgb(200, 40, 40)) };
match event {
    UiEvent::ColorChanged { widget_id, color } if widget_id == picker => {
        // Live preview while the panel is open.
        let _ = color;
    }
    UiEvent::ColorSelected { widget_id, color: Some(color) } if widget_id == picker => {
        println!("picked #{:02x}{:02x}{:02x}", color.r, color.g, color.b);
    }
    _ => {}
}
# Ok(())
# }
```

| Windows · Win32 | Linux · GTK4 | macOS · Cocoa | Web · WASM | TUI · Cell Grid |
|---|---|---|---|---|
| [<img src="../screenshots/windows/widgets/gui_widget_color_dialog.png" alt="Win32 color dialog trigger button and status label" width="180">](../screenshots/windows/widgets/gui_widget_color_dialog.png) | [<img src="../screenshots/linux/widgets/gui_widget_color_dialog.png" alt="GTK4 color dialog trigger button and status label" width="180">](../screenshots/linux/widgets/gui_widget_color_dialog.png) | [<img src="../screenshots/macos/widgets/gui_widget_color_dialog.png" alt="Cocoa color dialog trigger button and status label" width="180">](../screenshots/macos/widgets/gui_widget_color_dialog.png) | [<img src="../screenshots/web/widgets/gui_widget_color_dialog.png" alt="Web color dialog trigger button and status label" width="180">](../screenshots/web/widgets/gui_widget_color_dialog.png) | [<img src="../screenshots/tui/widgets/gui_widget_color_dialog.png" alt="TUI color dialog trigger button and status label" width="180">](../screenshots/tui/widgets/gui_widget_color_dialog.png) |

*Preview: The color picker trigger before the dialog opens (Windows Win32, Linux GTK4, macOS Cocoa, Web WASM, and TUI; `gui_widget_color_dialog`).*

### FontDialog

- Kind: `WidgetKind::FontDialog`
- Purpose: portable font picker with effects, a size-range restriction, and (lane-gated) help.
- Key options: `text` (button label), `font_dialog_data` (`FontDialogData { initial, effects, show_effects, min_size_pt, max_size_pt, fixed_pitch_only }`, configurable through `Ui::create_with`, `WidgetSpec::with_font_dialog_data`, or `Ui::set_font_dialog_data`).
- Common APIs: `Ui::set_font_dialog_data(...)` (kind-guarded; the shared validation rejects non-finite or inverted size ranges before anything is recorded, leaving the stored preferences untouched).
- Events: `UiEvent::FontChanged { descriptor }` — live preview with the size already clamped to the configured range, capability-gated so callers restore their previous state on a cancel; `UiEvent::FontSelected { selection: Option<(FontDescriptor, FontEffects)> }` — exactly one per activation, `None` meaning cancelled; `UiEvent::HelpRequested { widget_id }` for lanes that offer a help affordance (capability `font_dialog_help`).
- Range and cancel rules: the accepted descriptor is clamped through `FontDialogData::clamp_size` where the answer is produced (Mock clamps before emitting and the stored `initial` is clamped again on refresh), and a cancel preserves the previously stored descriptor and effects.
- Status: shared model, events, and deterministic Mock behaviour (`MockBackend::inject_font_dialog_result`) are in place; Win32 `ChooseFontW` mapping is implemented with native modal integration; Cocoa maps the widget to a push button that opens the shared `NSFontPanel`: `changeFont:` edits are converted to a `FontDescriptor` (family, size, weight, italic), clamped with `FontDialogData::clamp_size`, and emitted as `FontChanged`; closing the panel emits exactly one `FontSelected` (`Some` if the user changed anything, otherwise `None`), while effects are echoed from `font_dialog_data.effects` (underline/strikeout/color are not read from the panel) and `fixed_pitch_only` is not enforced; GTK4 maps the widget to a button opening a modal `gtk::FontDialog` (`choose_font` with `FontDialogData::clamp_size`). The `gui_widget_font_dialog` example exercises the shared API with gallery captures across Win32, Cocoa, GTK4, Web, and TUI.
- Example: [gui_widget_font_dialog.rs](../../apps/native-gui-examples/examples/gui_widget_font_dialog.rs).

**Code example**

```rust
# use native_gui::prelude::*;
# use native_gui::*;
# fn main() -> GuiResult<()> {
# let mut ui = Ui::new(MockBackend::default());
# let window = ui.create(WidgetKind::Window, Some("Demo"))?;
let picker = ui.create(WidgetKind::FontDialog, Some("Choose font…"))?;
let initial = FontDescriptor::new("Helvetica", 16.0);
ui.set_font_dialog_data(picker, FontDialogData::new(initial))?;
ui.attach(window, picker)?;

# let event = UiEvent::FontSelected { widget_id: picker, selection: Some((FontDescriptor::new("Georgia", 14.0), FontEffects::default())) };
match event {
    UiEvent::FontSelected { widget_id, selection: Some((font, _effects)) } if widget_id == picker => {
        println!("{} {:.0} pt", font.family, font.size_pt);
    }
    _ => {}
}
# Ok(())
# }
```

| Windows · Win32 | Linux · GTK4 | macOS · Cocoa | Web · WASM | TUI · Cell Grid |
|---|---|---|---|---|
| [<img src="../screenshots/windows/widgets/gui_widget_font_dialog.png" alt="Win32 font dialog trigger button and sample text" width="180">](../screenshots/windows/widgets/gui_widget_font_dialog.png) | [<img src="../screenshots/linux/widgets/gui_widget_font_dialog.png" alt="GTK4 font dialog trigger button and sample text" width="180">](../screenshots/linux/widgets/gui_widget_font_dialog.png) | [<img src="../screenshots/macos/widgets/gui_widget_font_dialog.png" alt="Cocoa font dialog trigger button and sample text" width="180">](../screenshots/macos/widgets/gui_widget_font_dialog.png) | [<img src="../screenshots/web/widgets/gui_widget_font_dialog.png" alt="Web font dialog trigger button and sample text" width="180">](../screenshots/web/widgets/gui_widget_font_dialog.png) | [<img src="../screenshots/tui/widgets/gui_widget_font_dialog.png" alt="TUI font dialog trigger button and sample text" width="180">](../screenshots/tui/widgets/gui_widget_font_dialog.png) |

*Preview: The font picker trigger before the dialog opens (Windows Win32, Linux GTK4, macOS Cocoa, Web WASM, and TUI; `gui_widget_font_dialog`).*

### Toolbar

- Kind: `WidgetKind::Toolbar`
- Purpose: a real tool strip with stable tool ids, replacing ad-hoc horizontal `Container` toolbars.
- Key options: `toolbar_items` (`Vec<ToolbarItem>` — `ToolbarItem::Tool(ToolSpec { .. })` rows and `ToolbarItem::Separator` gaps, configurable through `Ui::create_with`, `WidgetSpec::with_toolbar_items`, or `Ui::set_toolbar_items`) and `toolbar_orientation` (`Horizontal` by default, `Vertical` where the lane supports it).
- Model: `ToolId(u64)` is application-owned and never reused by the model, so a `ToolActivated` maps back to a command without title matching. `ToolSpec` carries `label`, `accessible_label` (the optional assistive-technology name, resolved by `ToolSpec::accessible_name()`), `tooltip`, `icon` (an `IconRole`), `display` (`IconAndText`/`IconOnly`/`TextOnly`), `enabled`/`visible`, `checkable`/`checked`, `radio_group` (the id of the group's first member, which owns the group), and `dropdown`. Separators carry no state.
- Common APIs: `Ui::set_toolbar_items(...)` (kind-guarded; validates unique ids and that every radio group is anchored on a checkable owner before anything is recorded, so a rejected list leaves the previous rows untouched), `Ui::set_toolbar_orientation(...)`, `Ui::update_tool(widget_id, tool_id, ToolUpdate { .. })` (patches `label`/`accessible_label`/`tooltip`/`icon`/`display`/`enabled`/`visible`/`dropdown` in place; `None` leaves a field untouched, so *clearing* one means sending a fresh `ToolbarItem` list through `set_toolbar_items`), and `Ui::set_tool_state(widget_id, tool_id, checked)` — the programmatic path, which applies radio exclusivity (checking a member unchecks its group peers), emits no events, and returns the tools whose state changed in toolbar order.
- Events: `UiEvent::ToolActivated { tool_id }` for a plain tool, `UiEvent::ToolToggled { tool_id, checked }` for a user toggle (one event per changed tool, so switching a radio group reports the uncheck and the check), `UiEvent::ToolDropdown { tool_id }` (the app composes the menu with the existing menu API), `UiEvent::ToolHovered { tool_id: Option<ToolId> }` (capability-gated hot-item tracking), and `UiEvent::ToolContext { tool_id }` for a right-click. A click produces exactly one of activated/toggled/dropdown, and a disabled or hidden tool consumes it silently.
- Accessible names (DEFENSE2-003): individual tools are not widgets, so they do not carry a `WidgetId` or an `AccessibilitySpec`. Set the announcement on the tool itself with `ToolSpec::with_accessible_label(name)` (or patch it later with `ToolUpdate::with_accessible_label(name)`) and read the resolved string back with `ToolSpec::accessible_name()`, whose fallback order is fixed so every lane announces the same text:
  1. `accessible_label` when it is set and not blank;
  2. otherwise the visible `label` when it is not blank — the visible text doubles as the accessible name;
  3. otherwise `tool <id>` (for example `tool 7` for `ToolId(7)`), so an icon-only tool with no label still announces something stable instead of reaching a screen reader unlabelled.
  The result is never empty. This resolver lives in the shared model; the native lanes that still build their tool buttons from `label` alone are not covered by this resolver yet.
- Icons & display modes: `ToolSpec.icon` resolves through the art provider
  (`IconRole`, `IconSize::Small`, active theme). `IconAndText` shows both;
  `IconOnly` keeps the label as a tooltip; `TextOnly` ignores the icon. A tool
  without an icon falls back to its label. Rebuilding rows after a theme change
  refreshes art. Win32 scales the raster for DPI; GTK delegates HiDPI scaling to
  the toolkit; Cocoa supplies native glyphs where available.
- Backend mappings:

  | Lane | Native strip | Important boundary |
  |---|---|---|
  | Mock | Recorded tool rows and deterministic click/hover/context fixtures | No native pixels |
  | Win32 | `TOOLBARCLASSNAME`, art-provider image list, check/radio state, drop-down requests, hot-item/context reporting, tooltips | Orientation is creation-time; a later vertical switch returns `UnsupportedCapability("toolbar_vertical")` |
  | GTK4 | `gtk::Box` composition of native buttons, icon/label children, and separators | Supports live orientation changes |
  | Cocoa | Window-owned `NSToolbar`, with native tool items and an AppKit delegate | Horizontal only; vertical returns `UnsupportedCapability("toolbar_vertical")` |

  Cocoa tool glyph and text-only affordance evidence is in the
  [live Cocoa contracts](../../crates/native-gui/tests/cocoa_contracts.rs). A native mapping
  does not imply support for every optional toolbar event or display behavior.
- Example: `gui_widget_toolbar` (native) + `mock_widget_toolbar` (headless) — the pair rebuilds a toolbar from the same `ToolbarItem` list (art-provider icons with `IconAndText`/`IconOnly`/`TextOnly` rows), drives clicks/hover/context, and asserts the silent radio-exclusive `set_tool_state` and icon patches; the native twin also reports the lane's answer for a runtime `Vertical` switch.

**Code example**

```rust
# use native_gui::prelude::*;
# use native_gui::*;
# fn main() -> GuiResult<()> {
# let mut ui = Ui::new(MockBackend::default());
# let window = ui.create(WidgetKind::Window, Some("Demo"))?;
const NEW: ToolId = ToolId(1);
const OPEN: ToolId = ToolId(2);
const SAVE: ToolId = ToolId(3);

let toolbar = ui.create(WidgetKind::Toolbar, None)?;
ui.set_toolbar_items(
    toolbar,
    vec![
        ToolbarItem::Tool(ToolSpec::new(NEW, "New").with_icon(IconRole::New)),
        ToolbarItem::Tool(
            ToolSpec::new(OPEN, "Open")
                .with_icon(IconRole::Open)
                .with_tooltip("Open a document"),
        ),
        ToolbarItem::separator(),
        ToolbarItem::Tool(ToolSpec::new(SAVE, "Save").with_icon(IconRole::Save)),
    ],
)?;
ui.attach(window, toolbar)?;

# let event = UiEvent::ToolActivated { widget_id: toolbar, tool_id: SAVE };
match event {
    UiEvent::ToolActivated { tool_id, .. } if tool_id == SAVE => {
        // Save the document.
    }
    _ => {}
}
# Ok(())
# }
```

| Windows · Win32 | Linux · GTK4 | macOS · Cocoa | Web · WASM | TUI · Cell Grid |
|---|---|---|---|---|
| [<img src="../screenshots/windows/widgets/gui_widget_toolbar.png" alt="Win32 toolbar example with command tools" width="180">](../screenshots/windows/widgets/gui_widget_toolbar.png) | [<img src="../screenshots/linux/widgets/gui_widget_toolbar.png" alt="GTK4 toolbar example with command tools" width="180">](../screenshots/linux/widgets/gui_widget_toolbar.png) | [<img src="../screenshots/macos/widgets/gui_widget_toolbar.png" alt="Cocoa toolbar example with command tools" width="180">](../screenshots/macos/widgets/gui_widget_toolbar.png) | [<img src="../screenshots/web/widgets/gui_widget_toolbar.png" alt="Web gui_widget_toolbar example" width="180">](../screenshots/web/widgets/gui_widget_toolbar.png) | [<img src="../screenshots/tui/widgets/gui_widget_toolbar.png" alt="TUI gui_widget_toolbar example" width="180">](../screenshots/tui/widgets/gui_widget_toolbar.png) |

*Preview: A composed native tool strip (Windows Win32, Linux GTK4, macOS Cocoa, Web WASM, and TUI; `gui_widget_toolbar`).
Sources: [native example](../../apps/native-gui-examples/examples/gui_widget_toolbar.rs) /
[Mock walkthrough](../../apps/native-gui-examples/examples/mock_widget_toolbar.rs).*

### TextInput

- Kind: `WidgetKind::TextInput`
- Purpose: single-line text entry.
- Key options: `text`, `text_selection` (a `(start, end)` character range), `completion_items` (the static suggestion list).
- Common APIs:
  - `Ui::set_text(...)`
  - `Ui::set_placeholder_text(...)` — placeholder shown when the field is empty (TextInput only)
  - `Ui::set_monospace(...)`, `Ui::set_font(...)`
  - `Ui::set_text_selection(input, start, end)` — selects a character range (start inclusive, end exclusive) in the control's current text; offsets count characters, so non-BMP text stays aligned with the shared contract (the Win32 lane converts to UTF-16 units internally). A `start > end` range is rejected, and non-text kinds report the typed `UnsupportedWidget("set_text_selection")`. Win32/GTK apply the range natively (`EM_SETSEL`, `select_region`); GTK, Win32, Mock, and Cocoa apply the range natively. Cocoa uses the field editor (`setSelectedRange:`), making the field first responder when no editor exists yet; a field that is not in a window returns a backend error because AppKit has no field editor to hold the selection.
  - `Ui::set_text_completion_items(input, items)` — sets the static completion/suggestion list. The shared model stores the full list; the lane filters it for the current text (case-insensitive prefix by default) and owns its popup, so keystroke latency stays in the native control. An empty list turns completion off. Only `TextInput` accepts the call (other kinds report the typed `UnsupportedWidget("set_text_completion_items")`), and the setter is transactional: a lane without a completion mapping reports `UnsupportedCapability("text_completion")` and the model keeps its previous list. Win32 is live: the edit binds a shell `IAutoComplete` (`CLSID_AutoComplete`, `ACO_AUTOSUGGEST`) over an `IEnumString` of the stored list, so the popup, filtering, and Up/Down/Enter/Escape handling belong to the shell; since that control reports neither a commit nor a dismissal, the lane derives exactly one event per popup session from `IAutoCompleteDropDown::GetDropDownStatus` plus the edit text — the edit holding the shell's reported item counts as `SuggestionSelected`, anything else as `SuggestionDismissed` — and never double-reports the keys the shell consumes. A dismissal that leaves the edit equal to the reported item (the text was typed out in full before clicking away) reports `SuggestionSelected`; the accepted text is identical, so the app's `Ui::set_text` writes nothing. While an IME composition is active the bridge stays silent (the popup is frozen with the composition). GTK is live: the entry carries a `GtkEntryCompletion` over a one-column `GtkListStore` with inline completion off (the popup is the only surface), the lane filters the stored list with the shared rule (case-insensitive prefix on the trimmed query), a commit suppresses GTK's own text replacement and reports `SuggestionSelected` so the application applies the text, and Escape, a focus leave, or a text change that empties the match set report `SuggestionDismissed` exactly once per session; while an IME preedit is active the popup is switched off (`popup-completion` false) so no completion key handling competes with the composition. Cocoa is live: the field's delegate answers `control:textView:completions:forPartialWordRange:indexOfSelectedItem:` from the shared list, filtered with the same case-insensitive prefix rule as GTK, and a popup session reports exactly one of `SuggestionSelected` / `SuggestionDismissed`. Up/Down/Enter and click belong to AppKit's field-editor popup. While the field editor holds marked (IME preedit) text, no candidates are offered, and an open session is dismissed when the composition takes over.
- Events: `UiEvent::TextChanged` (user typing and editing; programmatic `Ui::set_text` is silent), `UiEvent::TextSubmitted { text }` (Enter commits the field; GTK reports it through the entry's `activate`), plus the completion pair `UiEvent::SuggestionSelected { text }` (the user committed a suggestion — at most once per popup session; the app applies the accepted text with `Ui::set_text`) and `UiEvent::SuggestionDismissed` (the popup closed without acceptance; never follows a selection for the same session). Mock fixtures `inject_suggestion_selected` / `inject_suggestion_dismissed` script both events.
- Example: [gui_widget_text_input.rs](../../apps/native-gui-examples/examples/gui_widget_text_input.rs)

**Code example**

```rust
# use native_gui::prelude::*;
# use native_gui::*;
# fn main() -> GuiResult<()> {
# let mut ui = Ui::new(MockBackend::default());
# let window = ui.create(WidgetKind::Window, Some("Demo"))?;
let name = ui.create(WidgetKind::TextInput, None)?;
ui.set_placeholder_text(name, "Display name")?;
ui.attach(window, name)?;

# let event = UiEvent::TextSubmitted { widget_id: name, text: "Ada".into() };
match event {
    UiEvent::TextChanged { widget_id, text } if widget_id == name => {
        println!("typing: {text}");
    }
    UiEvent::TextSubmitted { widget_id, text } if widget_id == name => {
        println!("Enter pressed with {text}");
    }
    _ => {}
}
# Ok(())
# }
```

| Windows · Win32 | Linux · GTK4 | macOS · Cocoa | Web · WASM | TUI · Cell Grid |
|---|---|---|---|---|
| [<img src="../screenshots/windows/widgets/gui_widget_text_input.png" alt="Win32 text entry with completion instructions and event log" width="180">](../screenshots/windows/widgets/gui_widget_text_input.png) | [<img src="../screenshots/linux/widgets/gui_widget_text_input.png" alt="GTK4 text entry with completion instructions and event log" width="180">](../screenshots/linux/widgets/gui_widget_text_input.png) | [<img src="../screenshots/macos/widgets/gui_widget_text_input.png" alt="Cocoa text entry with completion instructions and event log" width="180">](../screenshots/macos/widgets/gui_widget_text_input.png) | [<img src="../screenshots/web/widgets/gui_widget_text_input.png" alt="Web gui_widget_text_input example" width="180">](../screenshots/web/widgets/gui_widget_text_input.png) | [<img src="../screenshots/tui/widgets/gui_widget_text_input.png" alt="TUI gui_widget_text_input example" width="180">](../screenshots/tui/widgets/gui_widget_text_input.png) |

*Preview: The text-input and completion demo at rest (Windows Win32, Linux GTK4, macOS Cocoa, Web WASM, and TUI;
`gui_widget_text_input`). The suggestion popup is not open in this frame.*

### TextArea

- Kind: `WidgetKind::TextArea`
- Purpose: multiline text editing/display.
- Key options: `text`, `text_selection` (a `(start, end)` character range).
- Common APIs: `Ui::set_text(...)`, `Ui::set_text_selection(area, start, end)` (see TextInput; offsets apply to the control's text), `Ui::set_monospace(...)`, `Ui::set_font(...)`, and `Ui::set_spell_check(...)` (built-in checker on Cocoa `NSTextView` and Mock; Win32 plain `EDIT` `TextArea`, GTK4, Web, and TUI return `UnsupportedCapability` — Win32 `IMF_SPELLCHECKING` applies only to `RichText`).
- Backend coverage: Mock stores text and tracks selections; Win32 hosts a multiline `EDIT` control; GTK wraps a `GtkTextView` in a `GtkScrolledWindow`; Cocoa hosts an `NSTextView` inside an `NSScrollView` configured with native `NSBezelBorder` border framing, ensuring multiline editor surfaces maintain distinct visual edges and do not bleed or clip invisibly into the white macOS window background.
- Events: `UiEvent::TextChanged` (user typing and editing; programmatic `Ui::set_text` is silent).
- Example: [gui_widget_text_area.rs](../../apps/native-gui-examples/examples/gui_widget_text_area.rs)

**Code example**

```rust
# use native_gui::prelude::*;
# use native_gui::*;
# fn main() -> GuiResult<()> {
# let mut ui = Ui::new(MockBackend::default());
# let window = ui.create(WidgetKind::Window, Some("Demo"))?;
let notes = ui.create(WidgetKind::TextArea, Some("First line\nSecond line"))?;
ui.set_min_size(notes, 480, 220)?;
ui.set_flex_grow(notes, 1.0)?;
ui.attach(window, notes)?;

# let event = UiEvent::TextChanged { widget_id: notes, text: "First line".into() };
match event {
    UiEvent::TextChanged { widget_id, text } if widget_id == notes => {
        println!("{} characters", text.chars().count());
    }
    _ => {}
}
# Ok(())
# }
```

| Windows · Win32 | Linux · GTK4 | macOS · Cocoa | Web · WASM | TUI · Cell Grid |
|---|---|---|---|---|
| [<img src="../screenshots/windows/widgets/gui_widget_text_area.png" alt="Win32 multiline text-area example" width="180">](../screenshots/windows/widgets/gui_widget_text_area.png) | [<img src="../screenshots/linux/widgets/gui_widget_text_area.png" alt="GTK4 multiline text-area example" width="180">](../screenshots/linux/widgets/gui_widget_text_area.png) | [<img src="../screenshots/macos/widgets/gui_widget_text_area.png" alt="Cocoa multiline text-area example" width="180">](../screenshots/macos/widgets/gui_widget_text_area.png) | [<img src="../screenshots/web/widgets/gui_widget_text_area.png" alt="Web gui_widget_text_area example" width="180">](../screenshots/web/widgets/gui_widget_text_area.png) | [<img src="../screenshots/tui/widgets/gui_widget_text_area.png" alt="TUI gui_widget_text_area example" width="180">](../screenshots/tui/widgets/gui_widget_text_area.png) |

*Preview: Multiline text editing (Windows Win32, Linux GTK4, macOS Cocoa, Web WASM, and TUI; `gui_widget_text_area`).*

### RichText

- Kind: `WidgetKind::RichText`
- Purpose: styled, rich-text presentation and interactive document editing with font variations, weights, links, background highlights, and in-flow inline images.
- Key options: `text`, `rich_text_runs` (a collection of `TextRun` styling spans with `TextStyle`), `rich_text_images` (in-flow inline images).
- Common APIs: `Ui::set_text(...)`, `Ui::set_rich_text_runs(id, runs)`, `Ui::set_rich_text_images(id, images)`, `Ui::set_text_selection(id, start, end)`, `Ui::set_monospace(...)`, and `Ui::set_spell_check(...)` (built-in checker on Cocoa `NSTextView`, Win32 RichEdit `IMF_SPELLCHECKING`, and Mock; GTK4, Web, and TUI return `UnsupportedCapability`).
- Backend coverage: Mock stores text, runs, and inline image anchors; GTK4 uses `GtkTextView` + `GtkTextBuffer` with named text tags and `GtkTextChildAnchor` + `GtkPicture` for inline images; Win32 uses Microsoft RichEdit 4.1 (`MSFTEDIT_CLASS`) with `EM_SETCHARFORMAT` and OLE picture insertion; Cocoa uses `NSTextView` with `NSAttributedString` and `NSTextAttachment`.
- Events: `UiEvent::TextChanged`, `UiEvent::UrlsDropped`, `UiEvent::TextDropped`, `UiEvent::FilesDropped`.
- Example: [gui_widget_rich_text.rs](../../apps/native-gui-examples/examples/gui_widget_rich_text.rs) (format toolbar and menu that style the selection); [gui_markdown_editor.rs](../../apps/native-gui-examples/examples/gui_markdown_editor.rs) shows RichText inside a full application.

**Code example**

```rust
# use native_gui::prelude::*;
# use native_gui::*;
# fn main() -> GuiResult<()> {
# let mut ui = Ui::new(MockBackend::default());
# let window = ui.create(WidgetKind::Window, Some("Demo"))?;
let doc = ui.create(WidgetKind::RichText, None)?;
ui.attach(window, doc)?;
ui.set_text(doc, "Bold and linked text")?;
ui.set_rich_text_runs(
    doc,
    &[
        TextRun::new(0..4, TextStyle { bold: true, ..TextStyle::new() }),
        TextRun::new(
            9..15,
            TextStyle {
                link: Some("https://example.com".to_owned()),
                underline: true,
                ..TextStyle::new()
            },
        ),
    ],
)?;
# Ok(())
# }
```

| Windows · Win32 | Linux · GTK4 | macOS · Cocoa | Web · WASM | TUI · Cell Grid |
|---|---|---|---|---|
| [<img src="../screenshots/windows/widgets/gui_widget_rich_text.png" alt="Win32 RichText document with bold, italic, underlined, link and highlighted runs under a format toolbar" width="180">](../screenshots/windows/widgets/gui_widget_rich_text.png) | [<img src="../screenshots/linux/widgets/gui_widget_rich_text.png" alt="GTK4 RichText document with bold, italic, underlined, link and highlighted runs under a format toolbar" width="180">](../screenshots/linux/widgets/gui_widget_rich_text.png) | [<img src="../screenshots/macos/widgets/gui_widget_rich_text.png" alt="Cocoa RichText document with bold, italic, underlined, link and highlighted runs under a format toolbar" width="180">](../screenshots/macos/widgets/gui_widget_rich_text.png) | [<img src="../screenshots/web/widgets/gui_widget_rich_text.png" alt="Web RichText document with bold, italic, underlined, link and highlighted runs under a format toolbar" width="180">](../screenshots/web/widgets/gui_widget_rich_text.png) | [<img src="../screenshots/tui/widgets/gui_widget_rich_text.png" alt="TUI RichText document with bold, italic, underlined, link and highlighted runs under a format toolbar" width="180">](../screenshots/tui/widgets/gui_widget_rich_text.png) |

*Preview: `gui_widget_rich_text` on Windows Win32, Linux GTK4, macOS Cocoa, Web WASM, and TUI.*

### VulkanCanvas

- Kind: `WidgetKind::VulkanCanvas`
- Purpose: drawable host for graphics demonstrations and native Vulkan handle
  access where the backend supports it; not a portable guarantee of GPU availability.
- Key options: `size`, `position`.
- Common APIs:
  - `Ui::vulkan_canvas_handle(...)`
  - `Ui::draw_demo_cube(...)`
- Current platform boundary: Cocoa rejects creation with
  `GuiError::UnsupportedCapability("vulkan_surface")`; a MoltenVK-backed
  Cocoa surface is not implemented. GTK4 and Win32 expose host handles;
  handle access can still fail until the native widget is shown. These flags
  describe host-surface integration, not whether a Vulkan SDK or device driver
  is installed.
- Discovery: `Ui::gpu_surface_capabilities()` returns
  `GpuSurfaceCapabilities`; `Ui::supports_capability("vulkan_surface")`
  checks a named capability. The Mock profile defaults to all capabilities and
  can be replaced with `MockBackend::set_gpu_surface_capabilities(...)`.
- Degradation: `Ui::set_gpu_degradation_policy(...)` selects
  `StrictFail` (default), `DiagnosticPlaceholder`, or `Canvas2DFallback` for
  future Vulkan canvas creation. `Ui::is_gpu_degraded(widget_id)` reports a
  successful fallback. Mock deterministically simulates both fallback modes;
  native backends currently advertise no automatic fallback renderer and
  refuse those policies with `UnsupportedCapability("gpu_degradation_fallback")`.
  A Mock 2D fallback accepts `Ui::set_canvas_scene(...)`; it does not imply a
  native fallback is shipped. See the
  [Testing Matrix](../quality/testing-matrix.md) for the capability boundary
  and platform support matrix.
- Events: none canvas-specific.
- Example: [gui_widget_vulkan_canvas.rs](../../apps/native-gui-examples/examples/gui_widget_vulkan_canvas.rs)

**Code example**

```rust
# use native_gui::prelude::*;
# use native_gui::*;
# fn main() -> GuiResult<()> {
# let mut ui = Ui::new(MockBackend::default());
# let window = ui.create(WidgetKind::Window, Some("Demo"))?;
// Check first: macOS has no Vulkan surface.
if ui.supports_capability("vulkan_surface") {
    let canvas = ui.create(WidgetKind::VulkanCanvas, None)?;
    ui.set_min_size(canvas, 640, 480)?;
    ui.attach(window, canvas)?;
    // After the window is shown, `ui.vulkan_canvas_handle(canvas)` returns
    // the native handles to build a Vulkan surface from.
}
# Ok(())
# }
```

| Windows · Win32 | Linux · GTK4 | macOS · Cocoa | Web · WASM | TUI · Cell Grid |
|---|---|---|---|---|
| [<img src="../screenshots/windows/widgets/gui_widget_vulkan_canvas.png" alt="Win32 VulkanCanvas demo showing a colored cube" width="180">](../screenshots/windows/widgets/gui_widget_vulkan_canvas.png) | [<img src="../screenshots/linux/widgets/gui_widget_vulkan_canvas.png" alt="GTK4 VulkanCanvas demo showing a colored cube" width="180">](../screenshots/linux/widgets/gui_widget_vulkan_canvas.png) | Not captured: Cocoa reports `UnsupportedCapability("vulkan_surface")` | [<img src="../screenshots/web/widgets/gui_widget_vulkan_canvas.png" alt="Web VulkanCanvas degradation placeholder" width="180">](../screenshots/web/widgets/gui_widget_vulkan_canvas.png) | [<img src="../screenshots/tui/widgets/gui_widget_vulkan_canvas.png" alt="TUI VulkanCanvas degradation placeholder" width="180">](../screenshots/tui/widgets/gui_widget_vulkan_canvas.png) |

*Preview: The cube demonstration (Windows Win32 and Linux GTK4; `gui_widget_vulkan_canvas`).
The manifest records the Cocoa cell as unsupported, so there is no macOS capture.
A captured demo frame is not proof of GPU availability on another host.*

### MetalCanvas

- Kind: `WidgetKind::MetalCanvas`
- Purpose: drawable host for Apple Metal graphics and native `CAMetalLayer` / `MTLDevice`
  surface access on macOS; backed by Mock for headless tests.
- Key options: `size`, `position`.
- Common APIs:
  - `Ui::metal_canvas_handle(...)`
  - `Ui::draw_demo_cube(...)`
- Current platform boundary: Native implementation is on macOS via Cocoa/AppKit;
  Win32 and GTK4 backends reject creation with `GuiError::UnsupportedCapability("metal_surface")`.
- Discovery: `Ui::gpu_surface_capabilities()` returns `metal_surface: true`
  on macOS Cocoa and in the default Mock profile.
- Events: none canvas-specific.
- Example: [gui_widget_metal_canvas.rs](../../apps/native-gui-examples/examples/gui_widget_metal_canvas.rs)

**Code example**

```rust
# use native_gui::prelude::*;
# use native_gui::*;
# fn main() -> GuiResult<()> {
# let mut ui = Ui::new(MockBackend::default());
# let window = ui.create(WidgetKind::Window, Some("Demo"))?;
// Metal surfaces exist on macOS only.
if ui.supports_capability("metal_surface") {
    let canvas = ui.create(WidgetKind::MetalCanvas, None)?;
    ui.set_min_size(canvas, 640, 480)?;
    ui.attach(window, canvas)?;
    // After the window is shown, `ui.metal_canvas_handle(canvas)` returns
    // the CAMetalLayer and device to render with.
}
# Ok(())
# }
```

| Windows · Win32 | Linux · GTK4 | macOS · Cocoa | Web · WASM | TUI · Cell Grid |
|---|---|---|---|---|
| Not captured: Win32 reports `UnsupportedCapability("metal_surface")` | Not captured: GTK4 reports `UnsupportedCapability("metal_surface")` | [<img src="../screenshots/macos/widgets/gui_widget_metal_canvas.png" alt="macOS MetalCanvas demo showing a colored cube" width="180">](../screenshots/macos/widgets/gui_widget_metal_canvas.png) | [<img src="../screenshots/web/widgets/gui_widget_metal_canvas.png" alt="Web MetalCanvas degradation placeholder" width="180">](../screenshots/web/widgets/gui_widget_metal_canvas.png) | [<img src="../screenshots/tui/widgets/gui_widget_metal_canvas.png" alt="TUI MetalCanvas degradation placeholder" width="180">](../screenshots/tui/widgets/gui_widget_metal_canvas.png) |

*Preview: The Metal cube demonstration (macOS Cocoa with Web and TUI labeled degradation placeholders; `gui_widget_metal_canvas`).*

### Checkbox

- Kind: `WidgetKind::Checkbox`
- Purpose: boolean on/off toggle.
- Key options: `text`, `checked`.
- Common APIs: `Ui::set_checked(...)`, `Ui::set_text(...)`.
- Events: `UiEvent::Toggled`.
- Example: [gui_widget_checkbox.rs](../../apps/native-gui-examples/examples/gui_widget_checkbox.rs)

**Code example**

```rust
# use native_gui::prelude::*;
# use native_gui::*;
# fn main() -> GuiResult<()> {
# let mut ui = Ui::new(MockBackend::default());
# let window = ui.create(WidgetKind::Window, Some("Demo"))?;
let autosave = ui.create(WidgetKind::Checkbox, Some("Save automatically"))?;
ui.set_checked(autosave, true)?;
ui.attach(window, autosave)?;

# let event = UiEvent::Toggled { widget_id: autosave, checked: false };
match event {
    UiEvent::Toggled { widget_id, checked } if widget_id == autosave => {
        println!("autosave {}", if checked { "on" } else { "off" });
    }
    _ => {}
}
# Ok(())
# }
```

| Windows · Win32 | Linux · GTK4 | macOS · Cocoa | Web · WASM | TUI · Cell Grid |
|---|---|---|---|---|
| [<img src="../screenshots/windows/widgets/gui_widget_checkbox.png" alt="Win32 boolean checkbox example" width="180">](../screenshots/windows/widgets/gui_widget_checkbox.png) | [<img src="../screenshots/linux/widgets/gui_widget_checkbox.png" alt="GTK4 boolean checkbox example" width="180">](../screenshots/linux/widgets/gui_widget_checkbox.png) | [<img src="../screenshots/macos/widgets/gui_widget_checkbox.png" alt="Cocoa boolean checkbox example" width="180">](../screenshots/macos/widgets/gui_widget_checkbox.png) | [<img src="../screenshots/web/widgets/gui_widget_checkbox.png" alt="Web gui_widget_checkbox example" width="180">](../screenshots/web/widgets/gui_widget_checkbox.png) | [<img src="../screenshots/tui/widgets/gui_widget_checkbox.png" alt="TUI gui_widget_checkbox example" width="180">](../screenshots/tui/widgets/gui_widget_checkbox.png) |

*Preview: A boolean toggle (Windows Win32, Linux GTK4, macOS Cocoa, Web WASM, and TUI; `gui_widget_checkbox`).*

### ComboBox

- Kind: `WidgetKind::ComboBox`
- Purpose: select one option from a drop-down list.
- Key options:
  - Items: create with `Ui::create_combo_box(&["Small", "Medium", "Large"])`.
    The older `text` form (`"Option A|Option B"`) still works but is
    deprecated, because an item can't contain `|`.
  - `selected_index`.
- Common APIs: `Ui::set_selected_index(...)` and `Ui::selected_index(...)`.
  `Ui::set_items(...)` replaces the options at runtime through
  `Backend::set_combo_box_items` across Mock, GTK4, Win32, Cocoa, Web, and TUI
  (Mock, GTK4, and Cocoa keep the native selection when it remains in range).
  `Ui::items(...)` reads the options back.
- Events: `UiEvent::SelectionChanged`.
- Example: [gui_widget_combo_box.rs](../../apps/native-gui-examples/examples/gui_widget_combo_box.rs)

**Code example**

```rust
# use native_gui::prelude::*;
# use native_gui::*;
# fn main() -> GuiResult<()> {
# let mut ui = Ui::new(MockBackend::default());
# let window = ui.create(WidgetKind::Window, Some("Demo"))?;
let size = ui.create_combo_box(&["Small", "Medium", "Large"])?;
ui.set_selected_index(size, 1)?;
ui.attach(window, size)?;

# let event = UiEvent::SelectionChanged { widget_id: size, selected: Some("Large".into()), index: Some(2) };
match event {
    UiEvent::SelectionChanged { widget_id, selected: Some(text), .. } if widget_id == size => {
        println!("size: {text}");
    }
    _ => {}
}
# Ok(())
# }
```

| Windows · Win32 | Linux · GTK4 | macOS · Cocoa | Web · WASM | TUI · Cell Grid |
|---|---|---|---|---|
| [<img src="../screenshots/windows/widgets/gui_widget_combo_box.png" alt="Win32 drop-down choice control" width="180">](../screenshots/windows/widgets/gui_widget_combo_box.png) | [<img src="../screenshots/linux/widgets/gui_widget_combo_box.png" alt="GTK4 drop-down choice control" width="180">](../screenshots/linux/widgets/gui_widget_combo_box.png) | [<img src="../screenshots/macos/widgets/gui_widget_combo_box.png" alt="Cocoa drop-down choice control" width="180">](../screenshots/macos/widgets/gui_widget_combo_box.png) | [<img src="../screenshots/web/widgets/gui_widget_combo_box.png" alt="Web gui_widget_combo_box example" width="180">](../screenshots/web/widgets/gui_widget_combo_box.png) | [<img src="../screenshots/tui/widgets/gui_widget_combo_box.png" alt="TUI gui_widget_combo_box example" width="180">](../screenshots/tui/widgets/gui_widget_combo_box.png) |

*Preview: A compact single-choice control (Windows Win32, Linux GTK4, macOS Cocoa, Web WASM, and TUI; `gui_widget_combo_box`).*

### MultiSelect

- Kind: `WidgetKind::MultiSelect`
- Purpose: select multiple options from a choice list.
- Key options:
  - `text` can carry option source (`Option A|Option B|...`).
  - `selected_indices`: array of selected zero-based indices.
- Common APIs: `Ui::set_selected_indices(...)`, `Ui::set_data_list_items(...)`.
- Events: `UiEvent::MultiSelectionChanged` (programmatic `Ui::set_selected_indices` is silent).
- Examples: [gui_widget_multi_select.rs](../../apps/native-gui-examples/examples/gui_widget_multi_select.rs) and [gui_multi_select_dropdown.rs](../../apps/native-gui-examples/examples/gui_multi_select_dropdown.rs)

**Code example**

```rust
# use native_gui::prelude::*;
# use native_gui::*;
# fn main() -> GuiResult<()> {
# let mut ui = Ui::new(MockBackend::default());
# let window = ui.create(WidgetKind::Window, Some("Demo"))?;
// Items are separated with `|`.
let toppings = ui.create(WidgetKind::MultiSelect, Some("Cheese|Mushrooms|Olives|Peppers"))?;
ui.set_selected_indices(toppings, &[0, 2])?;
ui.attach(window, toppings)?;

# let event = UiEvent::MultiSelectionChanged { widget_id: toppings, indices: vec![0, 1, 2] };
match event {
    UiEvent::MultiSelectionChanged { widget_id, indices } if widget_id == toppings => {
        println!("{} selected", indices.len());
    }
    _ => {}
}
# Ok(())
# }
```

| Windows · Win32 | Linux · GTK4 | macOS · Cocoa | Web · WASM | TUI · Cell Grid |
|---|---|---|---|---|
| [<img src="../screenshots/windows/widgets/gui_widget_multi_select.png" alt="Win32 multi-select list control" width="180">](../screenshots/windows/widgets/gui_widget_multi_select.png) | [<img src="../screenshots/linux/widgets/gui_widget_multi_select.png" alt="GTK4 multi-select list control" width="180">](../screenshots/linux/widgets/gui_widget_multi_select.png) | [<img src="../screenshots/macos/widgets/gui_widget_multi_select.png" alt="Cocoa multi-select list control" width="180">](../screenshots/macos/widgets/gui_widget_multi_select.png) | [<img src="../screenshots/web/widgets/gui_widget_multi_select.png" alt="Web gui_widget_multi_select example" width="180">](../screenshots/web/widgets/gui_widget_multi_select.png) | [<img src="../screenshots/tui/widgets/gui_widget_multi_select.png" alt="TUI gui_widget_multi_select example" width="180">](../screenshots/tui/widgets/gui_widget_multi_select.png) |

*Preview: Multiple-item selection (Windows Win32, Linux GTK4, macOS Cocoa, Web WASM, and TUI; `gui_widget_multi_select`).*

### ProgressBar

- Kind: `WidgetKind::ProgressBar`
- Purpose: indicate progress state.
- Key options:
  - `value` (commonly 0..100)
  - `text` parsing is backend-dependent in examples (`"35%"` pattern used in builder/mappings).
- Common APIs: `Ui::set_value(...)`, `Ui::set_text(...)`.
- Events: `UiEvent::ProgressChanged` may be emitted by backend when supported.
- Example: [gui_widget_progress_bar.rs](../../apps/native-gui-examples/examples/gui_widget_progress_bar.rs)

**Code example**

```rust
# use native_gui::prelude::*;
# use native_gui::*;
# fn main() -> GuiResult<()> {
# let mut ui = Ui::new(MockBackend::default());
# let window = ui.create(WidgetKind::Window, Some("Demo"))?;
let progress = ui.create(WidgetKind::ProgressBar, None)?;
ui.attach(window, progress)?;

// Report progress as work completes (0–100).
for done in [10, 40, 80, 100] {
    ui.set_value(progress, done)?;
}
# Ok(())
# }
```

| Windows · Win32 | Linux · GTK4 | macOS · Cocoa | Web · WASM | TUI · Cell Grid |
|---|---|---|---|---|
| [<img src="../screenshots/windows/widgets/gui_widget_progress_bar.png" alt="Win32 task-progress indicator" width="180">](../screenshots/windows/widgets/gui_widget_progress_bar.png) | [<img src="../screenshots/linux/widgets/gui_widget_progress_bar.png" alt="GTK4 task-progress indicator" width="180">](../screenshots/linux/widgets/gui_widget_progress_bar.png) | [<img src="../screenshots/macos/widgets/gui_widget_progress_bar.png" alt="Cocoa task-progress indicator" width="180">](../screenshots/macos/widgets/gui_widget_progress_bar.png) | [<img src="../screenshots/web/widgets/gui_widget_progress_bar.png" alt="Web gui_widget_progress_bar example" width="180">](../screenshots/web/widgets/gui_widget_progress_bar.png) | [<img src="../screenshots/tui/widgets/gui_widget_progress_bar.png" alt="TUI gui_widget_progress_bar example" width="180">](../screenshots/tui/widgets/gui_widget_progress_bar.png) |

*Preview: Task progress (Windows Win32, Linux GTK4, macOS Cocoa, Web WASM, and TUI; `gui_widget_progress_bar`).*

### DataList

- Kind: `WidgetKind::DataList`
- Purpose: list-oriented data display.
- Key options: `data_list_items`, `selected_index`.
- Common APIs:
  - `Ui::set_data_list_items(...)`
  - `Ui::set_row_icons(...)` — per-row `IconRole` images (an empty slice clears them)
  - `Ui::set_rows_keyed(...)` (keyed updates: `RowSet`/`RowKey` diffing, selection tracking, and in-place patches returning `RowDelta`)
  - `Ui::rows_end_visible(...)` (follow-tail check: whether the last row is inside the viewport)
  - `Ui::set_selected_index(...)`
  - `Ui::copy_to_clipboard(...)`, `Ui::paste_from_clipboard(...)`
- Events: `UiEvent::SelectionChanged`, `UiEvent::MultiSelectionChanged` (user selection; programmatic selection setters are silent), `UiEvent::Activated` (double-click).
- Backend coverage: Mock/GTK/Win32 store or render the rows natively; Cocoa maps the list to a single-column `NSTableView` in an `NSScrollView` with the `NativeGuiTableBridge` data source/delegate (captured examples in the [gallery](../screenshot-gallery.md); runtime evidence in [Cocoa contracts](../../crates/native-gui/tests/cocoa_contracts.rs)). Cocoa: The enclosing `NSScrollView` applies native `NSBezelBorder` border framing, ensuring empty lists and list backgrounds maintain distinct, recessed boundaries against the default white macOS window background instead of clipping or bleeding invisibly into surrounding window decorations. Win32: the keyed capabilities are native - a same-length `set_data_list_items` patches changed rows in place (`LB_DELETESTRING` + `LB_INSERTSTRING`, keeping selection and scroll), `clear_selection` clears through `LB_SETCURSEL`, and `visible_anchor`/`scroll_to_row` read and move `LB_GETTOPINDEX`/`LB_SETTOPINDEX`. GTK: `clear_selection` clears through `ListBox::unselect_all`, population splices the rendered rows (changed middle rewritten in place) instead of rebuilding, and `visible_anchor`/`scroll_to_row` map the nearest `GtkScrolledWindow`'s vertical adjustment to the topmost visible row and re-anchor through it.
- Examples: [gui_widget_data_list.rs](../../apps/native-gui-examples/examples/gui_widget_data_list.rs);
  [File Manager](../../apps/native-gui-examples/examples/gui_file_manager.rs) and
  [Photo Gallery](../../apps/native-gui-examples/examples/gui_photo_gallery.rs) (keyed sidebars).
- GTK size requests and computed layout bounds both activate a bounded
  `GtkScrolledWindow` viewport. Wrapping retains fixed/flow placement,
  split-pane slots and tab labels/current selection; it emits no user
  selection event. Unconstrained, unsized lists retain natural sizing.

**Code example**

```rust
# use native_gui::prelude::*;
# use native_gui::*;
# fn main() -> GuiResult<()> {
# let mut ui = Ui::new(MockBackend::default());
# let window = ui.create(WidgetKind::Window, Some("Demo"))?;
let recent = ui.create(WidgetKind::DataList, None)?;
ui.set_data_list_items(
    recent,
    &["report.pdf".to_owned(), "budget.xlsx".to_owned(), "notes.txt".to_owned()],
)?;
ui.attach(window, recent)?;

# let event = UiEvent::Activated { widget_id: recent, index: Some(0) };
match event {
    UiEvent::SelectionChanged { widget_id, selected: Some(name), .. } if widget_id == recent => {
        println!("selected {name}");
    }
    UiEvent::Activated { widget_id, index: Some(row) } if widget_id == recent => {
        println!("open item {row}");
    }
    _ => {}
}
# Ok(())
# }
```

| Windows · Win32 | Linux · GTK4 | macOS · Cocoa | Web · WASM | TUI · Cell Grid |
|---|---|---|---|---|
| [<img src="../screenshots/windows/widgets/gui_widget_data_list.png" alt="Win32 simple data-list example" width="180">](../screenshots/windows/widgets/gui_widget_data_list.png) | [<img src="../screenshots/linux/widgets/gui_widget_data_list.png" alt="GTK4 simple data-list example" width="180">](../screenshots/linux/widgets/gui_widget_data_list.png) | [<img src="../screenshots/macos/widgets/gui_widget_data_list.png" alt="Cocoa simple data-list example" width="180">](../screenshots/macos/widgets/gui_widget_data_list.png) | [<img src="../screenshots/web/widgets/gui_widget_data_list.png" alt="Web gui_widget_data_list example" width="180">](../screenshots/web/widgets/gui_widget_data_list.png) | [<img src="../screenshots/tui/widgets/gui_widget_data_list.png" alt="TUI gui_widget_data_list example" width="180">](../screenshots/tui/widgets/gui_widget_data_list.png) |

*Preview: Simple selectable records (Windows Win32, Linux GTK4, macOS Cocoa, Web WASM, and TUI; `gui_widget_data_list`).*

### DataGrid

- Kind: `WidgetKind::DataGrid`
- Purpose: tabular row/column data display.
- Cocoa fixed-height cells use one line with tail truncation rather than
  wrapping words into a hidden second line; the stored payload remains intact.
  Native cell-property readback across column rebuilds is verified by
  `grid_column_refresh_smoke`.
- Key options: `data_grid_rows`.
- Common APIs:
  - `Ui::set_data_grid_columns(id, &[ColumnSpec::new("Name"), ColumnSpec::new("Status")])`
    declares a header row, and `Ui::set_data_grid_data_rows(...)` sets the
    data under it. Selection events still report raw rows: use
    `Ui::data_grid_data_row(id, raw)` to map one to a data row (`None` for the
    header), and `Ui::select_data_grid_row(id, Some(i))` to select a data row. Column widths
    (`ColumnSpec::with_width`) are a hint applied best-effort via
    `set_data_grid_col_width` across Mock, Win32, GTK4, Cocoa, Web, and TUI;
    any lane reporting `UnsupportedCapability` keeps its default widths.
  - `Ui::set_data_grid_rows(...)`
  - `Ui::set_rows_keyed(...)` (keyed updates: `RowSet`/`RowKey` diffing, selection tracking, and in-place patches returning `RowDelta`)
  - `Ui::rows_end_visible(...)` (follow-tail check: whether the last row is inside the viewport)
  - `Ui::copy_to_clipboard(...)`, `Ui::paste_from_clipboard(...)`
- Events: `UiEvent::SelectionChanged` (click a line — `index` = row position, `selected` = first column) and `UiEvent::Activated` (double-click a line).
- Backend coverage: Mock stores the rows; GTK/Win32 draw a custom 2D grid (frozen panes, cell selection; Win32 cells render in the system message font - theme typography when a theme is set - and per-cell attribute fonts derive from that family at DPI-scaled sizes); Cocoa maps the grid to a multi-column `NSTableView` (`NativeGuiTableBridge` data source/delegate) where frozen leading rows float as group rows — frozen columns and cell-range `set_data_grid_selection` return a typed `GuiError::UnsupportedCapability` because `NSTableView` selects whole rows (captured examples in the [gallery](../screenshot-gallery.md); runtime evidence in [Cocoa contracts](../../crates/native-gui/tests/cocoa_contracts.rs)). Cocoa cell formatting and model-backed cell editing is implemented: for a grid installed through `Ui::set_data_grid_model`, the `NativeGuiTableBridge` delegate applies each cell's `GridCellAttr` and admits AppKit's in-place editor only for a `GridCellEditor::Text` cell, committing through `DataGridModel::set_value_at` and reporting `UiEvent::GridCellEditingFinished`; a grid set with `data_grid_rows` keeps `model: None` and stays read-only, as Mock's does. macOS runtime evidence for both paths stays gated on the `cocoa-macos` CI cell (see [DataGrid model tiers](../design/datagrid-model-tiers.md)). Win32: `clear_selection` drops the cell selection; `visible_anchor`/`scroll_to_row` map the vertical scroll offset to the row band at the effective (override-aware) row heights; a changed rows apply preserves the scroll position. GTK: `clear_selection` drops the cell selection; `visible_anchor`/`scroll_to_row` map the nearest `GtkScrolledWindow`'s vertical adjustment to the 24-pixel row band and re-anchor through it.
- Example: [gui_widget_data_grid.rs](../../apps/native-gui-examples/examples/gui_widget_data_grid.rs)

**Spreadsheet selection and copy.** In
[gui_spreadsheet](../../apps/native-gui-examples/examples/gui_spreadsheet.rs), click a cell, drag a
rectangle, Shift-click to extend from the anchor, or Ctrl-click to toggle cells.
GTK4 and Win32 emit `GridCellClicked` followed by `GridSelectionChanged` (unique
cells in row-major order); dragging emits selection changes without extra clicks.
The bottom selection line shows addresses such as `A2:C3` and the cell count,
independently of edit/copy messages. Use **Copy cells** or **Ctrl+C** with the grid
focused to copy quoted TSV: columns are separated by tabs, rows by CRLF, embedded
tabs/newlines/quotes are quoted, and unselected gaps inside the bounding rectangle
stay blank. An empty selection or clipboard failure is reported in the status
line. Cocoa currently selects/copies whole rows and displays that limitation;
cell-range parity is not implemented. GTK mouse gestures and clipboard content
are covered by `gtk_mouse_selection_and_clipboard` in
[spreadsheet_selection.rs](../../apps/native-gui-examples/tests/spreadsheet_selection.rs); Win32 is
cross-target compile-checked, not runtime-verified on Linux.

**Code example**

```rust
# use native_gui::prelude::*;
# use native_gui::*;
# fn main() -> GuiResult<()> {
# let mut ui = Ui::new(MockBackend::default());
# let window = ui.create(WidgetKind::Window, Some("Demo"))?;
let grid = ui.create(WidgetKind::DataGrid, None)?;
ui.set_data_grid_columns(
    grid,
    &[ColumnSpec::new("Item").with_width(160), ColumnSpec::new("Qty"), ColumnSpec::new("Price")],
)?;
ui.set_data_grid_data_rows(
    grid,
    &[
        vec!["Coffee".to_owned(), "2".to_owned(), "7.00".to_owned()],
        vec!["Bagel".to_owned(), "1".to_owned(), "3.25".to_owned()],
    ],
)?;
ui.attach(window, grid)?;

# let event = UiEvent::GridCellEditingFinished { widget_id: grid, row: 1, col: 1, new_value: "3".into() };
match event {
    UiEvent::GridCellClicked { widget_id, row, col } if widget_id == grid => {
        println!("clicked cell {row},{col}");
    }
    UiEvent::GridCellEditingFinished { widget_id, row, col, new_value } if widget_id == grid => {
        println!("cell {row},{col} is now {new_value}");
    }
    _ => {}
}
# Ok(())
# }
```

| Windows · Win32 | Linux · GTK4 | macOS · Cocoa | Web · WASM | TUI · Cell Grid |
|---|---|---|---|---|
| [<img src="../screenshots/windows/widgets/gui_widget_data_grid.png" alt="Win32 task grid with ID, Task, Owner, Status, and Priority columns" width="180">](../screenshots/windows/widgets/gui_widget_data_grid.png) | [<img src="../screenshots/linux/widgets/gui_widget_data_grid.png" alt="GTK4 task grid with ID, Task, Owner, Status, and Priority columns" width="180">](../screenshots/linux/widgets/gui_widget_data_grid.png) | [<img src="../screenshots/macos/widgets/gui_widget_data_grid.png" alt="Cocoa task grid with ID, Task, Owner, Status, and Priority columns" width="180">](../screenshots/macos/widgets/gui_widget_data_grid.png) | [<img src="../screenshots/web/widgets/gui_widget_data_grid.png" alt="Web gui_widget_data_grid example" width="180">](../screenshots/web/widgets/gui_widget_data_grid.png) | [<img src="../screenshots/tui/widgets/gui_widget_data_grid.png" alt="TUI gui_widget_data_grid example" width="180">](../screenshots/tui/widgets/gui_widget_data_grid.png) |

*Preview: A five-column task grid with sort controls (Windows Win32, Linux GTK4, macOS Cocoa, Web WASM, and TUI;
`gui_widget_data_grid`). Cell-level capabilities vary by lane; GTK4 fallback columns clip and ellipsize overflowing text within column boundaries.*

### Canvas

- Kind: `WidgetKind::Canvas`
- Purpose: retained custom-drawing surface for editor overlays, diagrams, and application scenes.
- Key options: `CanvasScene { logical_width, logical_height, primitives }` plus an optional `CanvasSurface` raster layer.
- Primitive types: `Rect`, `Line`, `Text`, and `Image` placeholders.
- Common APIs: `Ui::set_canvas_scene(...)`, `Ui::set_canvas_surface(...)` (RGBA8 surface painted beneath the scene; transparent pixels show the canvas background).
- Events: `PointerDown`, `PointerMove`, `PointerUp`, `KeyDown`, `KeyUp`, `Char` (IME commit and direct typing), and `CompositionChanged` (IME preedit lifecycle). Pointer `x`/`y` arrive at the application as widget-local logical pixels (96-DPI), projected once by `Ui` using the backend's scale factor; the default factor is `1.0`. Native-lane conformance is separate from this shared contract.
- Example: [gui_widget_canvas.rs](../../apps/native-gui-examples/examples/gui_widget_canvas.rs) (a diagram scene; clicks drop markers).
- Example consumers: [WYSIWYG Designer](../../apps/native-gui-examples/examples/gui_wysiwyg_editor.rs)
  (editor overlays) and [Drawing Board](../../apps/native-gui-examples/examples/gui_drawing_board.rs) (raster surface).
- Backend coverage: Mock stores the scene; GTK draws it through Cairo and rejects `Image` primitives with `UnsupportedWidget("canvas_image")`; Win32 replays Rect/Line/Text through GDI when painting, invalidates on scene replacement and resize, and returns a typed `UnsupportedWidget("canvas_image")` for scenes containing `Image` primitives; Cocoa replays Rect/Line/Text/Image through the `NativeGuiCanvasView` `drawRect:` override. A `CanvasSurface` raster layer composites over the white background and paints beneath the scene on Mock (recorded), Win32 (DIB blit from a window property; runtime probe `canvas_surface_paints_pixels_and_scene_overlays`), GTK (premultiplied Cairo surface; grid dots are suppressed while a surface is present), and Cocoa (premultiplied `NSBitmapImageRep`; cross-target check green).

**Code example**

```rust
# use native_gui::prelude::*;
# use native_gui::*;
# fn main() -> GuiResult<()> {
# let mut ui = Ui::new(MockBackend::default());
# let window = ui.create(WidgetKind::Window, Some("Demo"))?;
let canvas = ui.create(WidgetKind::Canvas, None)?;
ui.set_min_size(canvas, 320, 200)?;
ui.attach(window, canvas)?;

let mut scene = CanvasScene::new(320.0, 200.0);
scene.primitives.push(CanvasPrimitive::Rect {
    rect: CanvasRect { x: 20, y: 20, width: 120, height: 80 },
    fill: Some(Color::rgb(220, 235, 255)),
    stroke: Some(Color::rgb(40, 90, 160)),
    stroke_width: 2,
});
scene.primitives.push(CanvasPrimitive::Line {
    from: (20, 150),
    to: (300, 150),
    color: Color::rgb(90, 90, 90),
    width: 1,
});
ui.set_canvas_scene(canvas, &scene)?;

# let event = UiEvent::PointerDown { widget_id: canvas, x: 42.0, y: 64.0, button: 1 };
match event {
    UiEvent::PointerDown { widget_id, x, y, .. } if widget_id == canvas => {
        println!("pressed at {x},{y}"); // widget-local logical pixels
    }
    _ => {}
}
# Ok(())
# }
```

| Windows · Win32 | Linux · GTK4 | macOS · Cocoa | Web · WASM | TUI · Cell Grid |
|---|---|---|---|---|
| [<img src="../screenshots/windows/widgets/gui_widget_canvas.png" alt="Win32 Canvas drawing a three-box diagram with arrows under a drawing toolbar" width="180">](../screenshots/windows/widgets/gui_widget_canvas.png) | [<img src="../screenshots/linux/widgets/gui_widget_canvas.png" alt="GTK4 Canvas drawing a three-box diagram with arrows under a drawing toolbar" width="180">](../screenshots/linux/widgets/gui_widget_canvas.png) | [<img src="../screenshots/macos/widgets/gui_widget_canvas.png" alt="Cocoa Canvas drawing a three-box diagram with arrows under a drawing toolbar" width="180">](../screenshots/macos/widgets/gui_widget_canvas.png) | [<img src="../screenshots/web/widgets/gui_widget_canvas.png" alt="Web Canvas drawing a three-box diagram with arrows under a drawing toolbar" width="180">](../screenshots/web/widgets/gui_widget_canvas.png) | [<img src="../screenshots/tui/widgets/gui_widget_canvas.png" alt="TUI Canvas drawing a three-box diagram with arrows under a drawing toolbar" width="180">](../screenshots/tui/widgets/gui_widget_canvas.png) |

*Preview: `gui_widget_canvas` on Windows Win32, Linux GTK4, macOS Cocoa, Web WASM, and TUI.*

### PropertyGrid

- Kind: not a `WidgetKind`. `Ui::create_property_grid(model)` returns the `WidgetId` of a vertical `Container` host and builds the rows from native widgets, so each platform shows its own controls. The host does not scroll by itself; size its parent for the model or place it in a scrolling container.
- Feature: `property-grid` (enables the text, choice, container, and picker widget sets it uses).
- Purpose: an inspector for a typed `PropertyModel`, the same model the
  `properties` module validates and edits transactionally.
- Structure: categories become titled `GroupBox` frames; each property is a
  horizontal row with a `Label` (default width 140 logical pixels, see
  `set_property_grid_label_width`) and an editor that fills the rest of the row.
  Nested properties indent under their parent.
- Editors by value type:

  | Value | Editor | Commit |
  |---|---|---|
  | Text, path, integer, unsigned, float, aggregate | `TextInput` | Enter or focus loss; Escape restores the stored value |
  | Bool | `Checkbox` | on toggle |
  | Enum | `ComboBox` | on selection |
  | Flags | `MultiSelect` | on selection change |
  | Date | `DatePicker` | on change |
  | Color | `ColorDialog` button labelled `#RRGGBB` | when the dialog returns a color |

  Read-only properties keep their editor but disable it.
- Common APIs: `create_property_grid`, `property_grid_model`,
  `set_property_grid_model`, `update_property_grid` (run a closure against the
  model, then refresh editors in place or rebuild rows when the structure
  changed), `set_property_grid_value`, `set_property_grid_projection`
  (`ProjectionMode::Categorized` or `CategoryFree`), `set_property_expanded`,
  `set_property_grid_label_width`, `set_property_grid_veto`,
  `resolve_property_change`, `select_property`, `property_grid_editor`, and
  `property_grid_row`. `PROPERTY_GRID_FEATURES` reports what the composite
  supports.
- Events: `PropertyChanged { widget_id, property, previous, value }` after a
  user edit is committed; `PropertyEditRejected { widget_id, property, reason }`
  when text does not parse or the model refuses the value (the editor shows
  the stored value again); `PropertySelected` when an editor gains focus or
  `select_property` runs. With `set_property_grid_veto(grid, true)` a user edit
  first emits `PropertyChanging { token, proposed, .. }` and waits for
  `resolve_property_change`. Programmatic writes through the `Ui` methods are
  silent. The raw editor events (`TextChanged`, `Toggled`, and so on) still
  reach handlers registered on the editor widgets.
- Not supported yet: a user-facing expand/collapse toggle, a draggable column
  splitter, custom editors, multi-selection, filtering, and row
  virtualization (every row is a native control, so very large models cost one
  set of widgets per visible property).
- Examples: [gui_widget_property_grid.rs](../../apps/native-gui-examples/examples/gui_widget_property_grid.rs)
  (native window with a categorized/flat switch and a status line) and
  [mock_widget_property_grid.rs](../../apps/native-gui-examples/examples/mock_widget_property_grid.rs)
  (headless walkthrough).
- Tests: unit tests in `crates/native-gui-core/src/property_grid.rs`; the
  shared contract in `crates/native-gui/tests/property_grid_native.rs` runs on
  Mock and on the host backend (GTK under Xvfb, Win32, or Cocoa).

**Code example**

```rust
# use native_gui::prelude::*;
# use native_gui::*;
# #[cfg(feature = "property-grid")]
# fn main() -> GuiResult<()> {
# let mut ui = Ui::new(MockBackend::default());
# let window = ui.create(WidgetKind::Window, Some("Demo"))?;
let mut model = PropertyModel::new();
let appearance = model.add_category(None, "Appearance")?;
let caption = model.add_property(
    Some(appearance),
    "Caption",
    PropertyEditor::Text,
    PropertyValue::Text("Save changes".into()),
)?;
let visible = model.add_property(
    Some(appearance),
    "Visible",
    PropertyEditor::Checkbox,
    PropertyValue::Bool(true),
)?;

let grid = ui.create_property_grid(model)?;
ui.attach(window, grid)?;
ui.set_property_grid_projection(grid, ProjectionMode::Categorized)?;

# let event = UiEvent::PropertyChanged { widget_id: grid, property: visible, previous: PropertyValue::Bool(true), value: PropertyValue::Bool(false) };
match event {
    UiEvent::PropertyChanged { property, value, .. } if property == visible => {
        println!("Visible is now {value:?}");
    }
    UiEvent::PropertyEditRejected { property, reason, .. } => {
        println!("{property:?} kept its value: {reason}");
    }
    _ => {}
}
# let _ = caption;
# Ok(())
# }
# #[cfg(not(feature = "property-grid"))]
# fn main() {}
```

| Windows · Win32 | Linux · GTK4 | macOS · Cocoa | Web · WASM | TUI · Cell Grid |
|---|---|---|---|---|
| [<img src="../screenshots/windows/widgets/gui_widget_property_grid.png" alt="Win32 PropertyGrid with Appearance and Layout sections" width="180">](../screenshots/windows/widgets/gui_widget_property_grid.png) | [<img src="../screenshots/linux/widgets/gui_widget_property_grid.png" alt="GTK4 PropertyGrid with Appearance and Layout sections" width="180">](../screenshots/linux/widgets/gui_widget_property_grid.png) | [<img src="../screenshots/macos/widgets/gui_widget_property_grid.png" alt="Cocoa PropertyGrid with Appearance and Layout sections" width="180">](../screenshots/macos/widgets/gui_widget_property_grid.png) | [<img src="../screenshots/web/widgets/gui_widget_property_grid.png" alt="Web PropertyGrid with Appearance and Layout sections" width="180">](../screenshots/web/widgets/gui_widget_property_grid.png) | [<img src="../screenshots/tui/widgets/gui_widget_property_grid.png" alt="TUI PropertyGrid with Appearance and Layout sections" width="180">](../screenshots/tui/widgets/gui_widget_property_grid.png) |

*Preview: The PropertyGrid example with its menu bar and toolbar (Windows Win32, Linux GTK4, macOS Cocoa, Web WASM, and TUI; `gui_widget_property_grid`).*

### StyledText

- Kind: not a `WidgetKind`. `Ui::create_styled_text(text)` returns a `RichText` widget with a monospace face and keeps a `StyledDocument` for it, so typing, selection, the clipboard, IME and accessibility are the platform's (`GtkTextView`, a RichEdit control, `NSTextView`).
- Positions are characters, lines are 0-based, and line breaks are normalized to `\n`.
- Styling: a `StyleTable` of named `TextStyle`s and a `StyledTextLexer` (`RustLexer`, `JsonLexer`, `PlainLexer`, `builtin_lexer(name)`, or your own). After every edit the document is restyled and only changed runs are pushed to the control.
- Document API (`StyledDocument`): `insert`, `delete`, `replace`, `append`, `set_text`, `load`; `undo`, `redo`, `begin_undo_group`/`end_undo_group`, `set_save_point`, `is_dirty`; `line_count`, `line_start`, `line_text`, `line_column`, `position_of`; `find`, `replace_all`; `indent_lines`, `dedent_lines`; `add_marker` (line background) and `add_indicator` (range overlay), both of which follow edits; `set_read_only`.
- Common `Ui` APIs: `create_styled_text`, `styled_text`, `update_styled_text` (run a closure against the document, then show the result), `set_styled_text_lexer`, `styled_text_undo`, `styled_text_redo`, `styled_text_find` (from the selection, wrapping), `styled_text_caret`, `styled_text_selected_lines`, `styled_text_go_to_line`.
- Events: `StyledTextModified { widget_id, position, deleted, inserted }` after a user edit, and `StyledTextSavePointChanged { widget_id, dirty }` when a user edit leaves or returns to the save point. Changes through the `Ui` methods are silent. The control's own `TextChanged` still arrives. The platform undo shortcut belongs to the native control; its result comes back as a user edit.
- Not supported yet: line-number or symbol margins, folding, autocompletion, call tips, multiple carets, regular-expression search, and incremental lexing for very large files.
- Examples: [gui_widget_styled_text.rs](../../apps/native-gui-examples/examples/gui_widget_styled_text.rs) (language switch, find, undo/redo, indent, a marked line and a flagged word) and [mock_widget_styled_text.rs](../../apps/native-gui-examples/examples/mock_widget_styled_text.rs) (headless walkthrough).
- Tests: unit tests in `crates/native-gui-core/src/styled_text.rs`; the shared contract in `crates/native-gui/tests/styled_text_native.rs` runs on Mock and on the host backend (GTK under Xvfb, Win32, or Cocoa).

**Code example**

```rust
# use native_gui::prelude::*;
# use native_gui::*;
# #[cfg(feature = "styled-text")]
# fn main() -> GuiResult<()> {
# let mut ui = Ui::new(MockBackend::default());
# let window = ui.create(WidgetKind::Window, Some("Demo"))?;
let editor = ui.create_styled_text("fn main() {\n    println!(\"hi\");\n}\n")?;
ui.set_styled_text_lexer(editor, Box::new(RustLexer))?;
ui.attach(window, editor)?;

// Edit the document from code; the control is restyled afterwards.
ui.update_styled_text(editor, |doc| doc.set_save_point())?;
let first = ui.styled_text_find(editor, "println", FindOptions::default())?;

# let event = UiEvent::StyledTextSavePointChanged { widget_id: editor, dirty: true };
match event {
    UiEvent::StyledTextSavePointChanged { widget_id, dirty } if widget_id == editor => {
        println!("unsaved changes: {dirty}");
    }
    _ => {}
}
# let _ = first;
# Ok(())
# }
# #[cfg(not(feature = "styled-text"))]
# fn main() {}
```

| Windows · Win32 | Linux · GTK4 | macOS · Cocoa | Web · WASM | TUI · Cell Grid |
|---|---|---|---|---|
| [<img src="../screenshots/windows/widgets/gui_widget_styled_text.png" alt="Win32 StyledText editor showing syntax-colored Rust code" width="180">](../screenshots/windows/widgets/gui_widget_styled_text.png) | [<img src="../screenshots/linux/widgets/gui_widget_styled_text.png" alt="GTK4 StyledText editor showing syntax-colored Rust code" width="180">](../screenshots/linux/widgets/gui_widget_styled_text.png) | [<img src="../screenshots/macos/widgets/gui_widget_styled_text.png" alt="Cocoa StyledText editor showing syntax-colored Rust code" width="180">](../screenshots/macos/widgets/gui_widget_styled_text.png) | [<img src="../screenshots/web/widgets/gui_widget_styled_text.png" alt="Web StyledText editor showing syntax-colored Rust code" width="180">](../screenshots/web/widgets/gui_widget_styled_text.png) | [<img src="../screenshots/tui/widgets/gui_widget_styled_text.png" alt="TUI StyledText editor showing syntax-colored Rust code" width="180">](../screenshots/tui/widgets/gui_widget_styled_text.png) |

*Preview: The StyledText example with its menu bar and toolbar (Windows Win32, Linux GTK4, macOS Cocoa, Web WASM, and TUI; `gui_widget_styled_text`).*

### WebView

- Kind: not a `WidgetKind`. `Ui::create_webview(options)` returns a `Container` that hosts the platform's browser engine and keeps it sized to the container: WebView2 on Windows (`webview2-com`), `WKWebView` on macOS (`objc2-web-kit`), and WebKitGTK 6.0 on Linux (`webkit6`). Attach it, size it and give it flex grow like any other widget.
- Feature: `webview`, off by default. The default build links no browser engine.
- Requirements: Windows needs the Microsoft Edge WebView2 Runtime (Evergreen). It ships with current Windows 10 and 11; when it is missing, `Ui::webview_engine` and `Ui::create_webview` return `WebViewError::RuntimeUnavailable` with a link to the installer. Linux builds need the WebKitGTK 6.0 development package (`libwebkitgtk-6.0-dev` on Debian and Ubuntu) and the runtime library on the target machine. macOS needs nothing extra.
- Licensing: WebKitGTK is LGPL-2.1. `webkit6` links the system `libwebkitgtk-6.0` shared library dynamically, so an application built with the `webview` feature keeps its own license; it should ship WebKitGTK as a separate system package rather than linking it statically. WebView2 and `WKWebView` are system components.
- Options (`WebViewOptions`, fixed at creation): `devtools(bool)` turns on the engine's inspector; `allow_navigation(prefix)` limits page-started navigations to URLs with that prefix (repeatable; none set allows every URL); `user_agent(text)` replaces the user agent.
- Content and history: `webview_load_url`, `webview_load_html(html, base_url)` (relative links resolve against `base_url`, which also becomes the page's URL and origin), `webview_reload`, `webview_stop`, `webview_go_back`, `webview_go_forward`, and `webview_state` (URL, title, loading, can go back or forward).
- Scripts and messages: `webview_evaluate_script(script)` returns an `OperationId` and the result arrives as `WebViewScriptResult { widget_id, operation, result }`, where `result` is `Ok` with the JSON of the returned value or `Err` with the exception text. Every page gets `window.nativeGui.postMessage(text)`, which arrives as `WebViewMessage { widget_id, source, body }`, and `window.nativeGui.addEventListener("message", listener)`, which receives `webview_post_message(text)`. Messages from subframes are ignored.
- Policy: the application's own loads always go through. Back, forward and reload are not checked again. A page-started navigation outside the allowed prefixes is refused and reported as `WebViewNavigationBlocked { widget_id, url }`. Requests for a new window (`window.open`, `target="_blank"`) are always refused and reported the same way. Permission requests (camera, microphone, location, notifications) are denied.
- Events: `WebViewLoadStarted`, `WebViewLoadFinished`, `WebViewLoadFailed { error }`, `WebViewTitleChanged`, `WebViewNavigationBlocked`, `WebViewMessage`, `WebViewScriptResult`, and `WebViewEngineFailed` when the engine cannot start or its content process ends.
- Platform notes: WebView2 starts asynchronously, so calls made before it is ready are queued and run in order. On Linux, a document shown with `webview_load_html` is not a history entry, so going back from a page loaded after it returns to the entry before it; on Windows and macOS 12 and later it is an entry. The message for a refused connection is the engine's own text.
- Not supported yet: downloads, find in page, zoom, printing and PDF export, persistent or separate profiles and clearing browsing data, custom URL schemes, and permission prompts. Developer tools can be turned on but not opened from code.
- Examples: [gui_widget_webview.rs](../../apps/native-gui-examples/examples/gui_widget_webview.rs) (menu and toolbar with back, forward, reload, stop and home, an address bar, a page that talks to the application, and a link the policy refuses) and [mock_widget_webview.rs](../../apps/native-gui-examples/examples/mock_widget_webview.rs) (headless walkthrough). Run the desktop example with `--features <backend>,webview`.
- Tests: unit tests in `crates/native-gui-core/src/webview.rs`; the shared contract in `crates/native-gui/tests/webview_native.rs` runs on Mock and on the host backend (GTK under Xvfb, Win32, or Cocoa) with `--features e2e,webview`.

**Code example**

```rust
# use native_gui::prelude::*;
# use native_gui::*;
# #[cfg(feature = "webview")]
# fn main() -> GuiResult<()> {
# let mut ui = Ui::new(MockBackend::default());
# let window = ui.create(WidgetKind::Window, Some("Demo"))?;
let view = ui.create_webview(WebViewOptions::new().allow_navigation("https://"))?;
ui.set_flex_grow(view, 1.0)?;
ui.attach(window, view)?;
ui.webview_load_url(view, "https://example.com/")?;

# let event = UiEvent::WebViewTitleChanged { widget_id: view, title: "Example Domain".into() };
match event {
    UiEvent::WebViewTitleChanged { widget_id, title } if widget_id == view => {
        ui.set_text(window, &title)?;
    }
    UiEvent::WebViewNavigationBlocked { widget_id, url } if widget_id == view => {
        println!("refused {url}");
    }
    _ => {}
}
# Ok(())
# }
# #[cfg(not(feature = "webview"))]
# fn main() {}
```

| Windows · Win32 | Linux · GTK4 | macOS · Cocoa | Web · WASM | TUI · Cell Grid |
|---|---|---|---|---|
| [<img src="../screenshots/windows/widgets/gui_widget_webview.png" alt="Win32 WebView example showing a page, address bar and toolbar" width="180">](../screenshots/windows/widgets/gui_widget_webview.png) | [<img src="../screenshots/linux/widgets/gui_widget_webview.png" alt="GTK4 WebView example showing a page, address bar and toolbar" width="180">](../screenshots/linux/widgets/gui_widget_webview.png) | [<img src="../screenshots/macos/widgets/gui_widget_webview.png" alt="Cocoa WebView example showing a page, address bar and toolbar" width="180">](../screenshots/macos/widgets/gui_widget_webview.png) | Not supported: the Web lane has no embedded browser view | Not supported: the terminal lane has no browser engine |

*Preview: The WebView example with its menu bar, toolbar and address bar (Windows Win32 with WebView2, Linux GTK4 with WebKitGTK, and macOS Cocoa with `WKWebView`; `gui_widget_webview`). The Web and TUI lanes do not provide a WebView.*

### System Tray and Status Icons

- Capability: Application-level notification area / system status bar icon service.
- Architecture: System tray icons are owned directly by `Ui<B>` outside the hierarchical layout tree; they do not have a `WidgetId` and do not participate in hierarchical layout.
- Key specification: `TrayIconSpec { id, tooltip, menu, visible, icon_bytes }`.
- Icon encoding contract: `icon_bytes` is one shared payload, not a per-lane format. Its portable shape is a **square straight-alpha RGBA raster** — `side * side * 4` bytes in row-major order, the same layout as `StockIcon`; Win32 consumes exactly that shape and premultiplies it into a `HICON`. A lane whose native image loader recognises container formats may *additionally* accept an **encoded image** (Cocoa sniffs PNG, TIFF, ICNS, JPEG, GIF, BMP and the ISO base media `ftyp` family and hands the bytes to `NSImage`). A payload that fits neither shape is refused with a typed error rather than silently replaced by default art, and `None` leaves the icon on the platform default image. Cocoa also premultiplies the raster, mirroring the canvas surface path.
- Common APIs:
  - `Ui::create_tray_icon(&mut self, tooltip: &str) -> GuiResult<TrayIconId>` — creates a visible icon on the platform default image.
  - `Ui::create_tray_icon_with_icon(&mut self, tooltip: &str, icon_bytes: Vec<u8>) -> GuiResult<TrayIconId>` — the same call with pixels attached to `TrayIconSpec::icon_bytes`. A lane that cannot decode the payload fails the call.
  - `Ui::destroy_tray_icon(&mut self, id: TrayIconId) -> GuiResult<()>`
  - `Ui::set_tray_icon_tooltip(&mut self, id: TrayIconId, tooltip: &str) -> GuiResult<()>`
  - `Ui::set_tray_icon_menu(&mut self, id: TrayIconId, menu: Option<MenuId>) -> GuiResult<()>`
  - `Ui::set_tray_icon_visible(&mut self, id: TrayIconId, visible: bool) -> GuiResult<()>`
  - `Ui::set_tray_icon_icon(&mut self, id: TrayIconId, icon_bytes: Option<Vec<u8>>) -> GuiResult<()>` — replaces the icon pixels using the same encoding contract, or restores the platform default image with `None`. The stored specification is updated only after the lane accepted the payload, so a lane that cannot swap pixels returns `GuiError::UnsupportedCapability("tray_icon")` and leaves the icon (and its spec) unchanged.
  - `Ui::tray_icon(id) -> Option<&TrayIconSpec>` / `Ui::tray_icons() -> &HashMap<TrayIconId, TrayIconSpec>` — read-only inspection of the registered icons.
- Events: Menu items bound to the tray icon dispatch the portable `UiEvent::MenuItemSelected { menu_id, item_id }` through the ordinary menu path (an existing `MenuId` is reused; there is no parallel tray menu tree). A plain click on an item with no menu dispatches `UiEvent::Clicked` — a tray icon is not a widget, so the shared event carries the tray id in the `widget_id` slot (`WidgetId(tray_id.get())`), which is the mapping both the GTK `StatusNotifierItem.Activate` handler and the Cocoa `NSStatusItem` button action use. `TrayEvent` (`Clicked`/`DoubleClicked`/`RightClicked`) and `TrayIconId` describe the same interactions in the shared model for lanes that report them directly.
- Backend coverage:
  - **MockBackend**: Complete deterministic lifecycle, inspection state (`tray_icons` map), and pixel-update/clear support via `Backend::set_tray_icon_icon` (verified by `functional_tray_icon_lifecycle_and_mock_contract` and `functional_tray_icon_bytes_reach_the_backend` in `crates/native-gui/tests/functional_flow.rs`).
  - **Linux GTK4**: FreeDesktop D-Bus `org.kde.StatusNotifierItem` (and `com.canonical.dbusmenu`) registration with session watcher detection; gracefully returns typed `Err(GuiError::UnsupportedCapability("status_notifier_item"))` when running headless or without an SNI host (`gtk_system_tray_contracts`). Square straight-alpha RGBA `icon_bytes` convert to ARGB32 `IconPixmap` on create and update/restore via `Backend::set_tray_icon_icon` (emitting `NewIcon`, refusing invalid payloads transactionally; verified by unit tests and `gtk_system_tray_contracts`).
  - **Windows Win32**: `Shell_NotifyIconW`/`NOTIFYICONDATAW` against a hidden tray host window — `NIM_ADD` → `NIM_SETVERSION(4)` → `NIF_SHOWTIP`, tooltip/visibility via `NIM_MODIFY`, `NIM_DELETE` plus `HICON` teardown on destroy and drop, straight-alpha RGBA → premultiplied-BGRA `HICON`, portable `MenuId` popups through `TrackPopupMenuEx`, and `TaskbarCreated` re-add recovery. Both `create_tray_icon_with_icon` and `set_tray_icon_icon` (valid RGBA updates, transactional refusal of invalid payloads, and `None` restore to stock art) are implemented and verified by `win32_system_tray_contract` in `crates/native-gui/tests/win32_contracts.rs` and `crates/native-gui-win32/src/tray.rs` unit tests.
  - **macOS Cocoa**: `NSStatusItem`/`NSStatusBar` with an existing `MenuId` attached as the item's `NSMenu` (menu reuse — selections dispatch the shared `UiEvent::MenuItemSelected`; an item carrying an `NSMenu` pops that menu on click per AppKit semantics, while an item without a menu invokes its button action to dispatch `UiEvent::Clicked` with `WidgetId(tray_id.get())`), tooltip and `visible` mapped onto the item, and explicit `removeStatusItem:` teardown on removal and drop; `icon_bytes` is decoded as an encoded container or a square straight-alpha RGBA raster on both `create_tray_icon_with_icon` and `set_tray_icon_icon` (transactional decode before replacing the live `NSImage`, with `None` restoring the platform default image). Verified on macOS AppKit by `cocoa_system_tray_contract` in `crates/native-gui/tests/cocoa_contracts.rs`, bitmap readback unit tests in `crates/native-gui-cocoa/src/lib.rs`, and the live main-thread `tray_live_smoke` example (`crates/native-gui-cocoa/examples/tray_live_smoke.rs`).
- Example: [gui_tray_icon.rs](../../apps/native-gui-examples/examples/gui_tray_icon.rs) (demonstrates tray creation, tooltip counter updates, context menu actions, and minimize-to-tray flow).

**Code example**

```rust
# use native_gui::prelude::*;
# use native_gui::*;
# fn main() -> GuiResult<()> {
# let mut ui = Ui::new(MockBackend::default());
# let window = ui.create(WidgetKind::Window, Some("Demo"))?;
let tray = ui.create_tray_icon("Sync is running")?;
let menu = ui.create_menu()?;
let pause = ui.add_menu_item(menu, "Pause syncing")?;
let quit = ui.add_menu_item(menu, "Quit")?;
ui.set_tray_icon_menu(tray, Some(menu))?;

# let event = UiEvent::MenuItemSelected { menu_id: menu, item_id: quit };
match event {
    UiEvent::MenuItemSelected { item_id, .. } if item_id == pause => {
        ui.set_tray_icon_tooltip(tray, "Sync is paused")?;
    }
    UiEvent::MenuItemSelected { item_id, .. } if item_id == quit => {
        ui.destroy_tray_icon(tray)?;
    }
    _ => {}
}
# Ok(())
# }
```

| Windows · Win32 | Linux · GTK4 | macOS · Cocoa | Web · WASM | TUI · Cell Grid |
|---|---|---|---|---|
| [<img src="../screenshots/windows/widgets/gui_tray_icon.png" alt="Win32 tray icon example window" width="180">](../screenshots/windows/widgets/gui_tray_icon.png) | [<img src="../screenshots/linux/widgets/gui_tray_icon.png" alt="GTK4 tray icon example window" width="180">](../screenshots/linux/widgets/gui_tray_icon.png) | [<img src="../screenshots/macos/widgets/gui_tray_icon.png" alt="Cocoa tray icon example window" width="180">](../screenshots/macos/widgets/gui_tray_icon.png) | [<img src="../screenshots/web/demos/gui_tray_icon.png" alt="Web tray example with a placeholder note in place of a tray icon" width="180">](../screenshots/web/demos/gui_tray_icon.png) | [<img src="../screenshots/tui/demos/gui_tray_icon.png" alt="TUI tray example with a labeled placeholder in place of a tray icon" width="180">](../screenshots/tui/demos/gui_tray_icon.png) |

*Preview: The tray icon example window (Windows Win32, Linux GTK4, macOS Cocoa, Web WASM, and TUI; `gui_tray_icon`). The icon itself sits in the system tray or menu bar, outside the captured window. The Linux capture runs on a headless display with no tray host, so the example reports that and stays window-only; the Web and TUI lanes have no notification area and show a labeled placeholder.*

## Try a widget

Run a preview on its matching desktop host from the repository root:

| Host | Button example |
|---|---|
| Linux with GTK4 libraries and a display | `cargo run --features gtk-backend --example gui_widget_button` |
| Windows | `cargo run --features windows-backend --example gui_widget_button` |
| macOS | `cargo run --features cocoa-backend --example gui_widget_button` |

Replace `gui_widget_button` with the linked example's filename stem.
Enable only the backend for your host; empty default features do not open a
native window. Vulkan demonstrations have additional graphics requirements:
see their source and the [Testing Matrix](../quality/testing-matrix.md).

For an interactive catalog rather than one widget at a time, run
`gui_controls_lab` with the same host feature. Its preview, property controls,
and event log help you connect the options above to actual interactions.

## Related examples and docs

- [Controls Lab](../../apps/native-gui-examples/examples/gui_controls_lab.rs): browse widgets interactively.
- [Composite baseline](../../apps/native-gui-examples/examples/gui_multi_widget.rs): combine several controls.
- [Styling showcase](../../apps/native-gui-examples/examples/gui_widget_background_colors.rs): compare native backgrounds.
- [Menu flow](../../apps/native-gui-examples/examples/gui_menu_example.rs) and [event dispatch](../../apps/native-gui-examples/examples/gui_event_dispatch.rs): wire interactions.
- [System Tray & Daemon](../../apps/native-gui-examples/examples/gui_tray_icon.rs): portable notification area service, dynamic tooltips, context menus, and minimize-to-tray flows.
- [TODO Board](../../apps/native-gui-examples/examples/gui_todo_board.rs) / [Mock twin](../../apps/native-gui-examples/examples/mock_todo_board.rs): application state, routing, and bindings.
- [Tutorial](../guides/tutorial.md): build your first interface.
- [Screenshot Gallery](../screenshot-gallery.md): compare all captured desktop lanes.
- [Testing Matrix](../quality/testing-matrix.md): check capability and evidence status.
- [Capture script](../../scripts/capture_gui_widget_screenshots.sh): reproduce GTK widget previews.
- [Documentation hub](../README.md): find the rest of the guides and references.

[Back to widget chooser](#category-index)
