# Chapter 21 — Cocoa: Real Controls on macOS

![Chapter 21 Illustration](../media/ch21-1792464142478-39ab186c.jpg)

> **The High Tribunal** 
> *Clasping a confidential dossier marked "CASE 21" to her chest, an investigator ascends the cracked marble steps of a neoclassical hall of justice. Above the pillared pediment, phantom jurists raise hands in the sunset clouds, weighing their verdicts on floating scales of justice. At the foot of the stairs, a judge's gavel and a white lily rest in quiet testimony.*
>
> **The Engineering Reality** 
> macOS judges apps strictly. Its users expect Apple's look, Apple's fonts, and Apple's rules, and Apple itself checks your app before it will run on other people's Macs (that check is called notarization). This chapter takes you into that hall: how Rust talks to AppKit through the `objc2` crate, how `NSApplication`, `NSWindow`, and `NSView` fit together, and why everything has to happen on the main thread.

It is tempting to treat macOS as "later". Then release week arrives, Apple's
notarization check rejects your build, and later becomes now. This chapter makes
sure the Mac side is not a mystery when that happens.

**Cocoa** is Apple's name for the frameworks behind Mac apps; **AppKit** is the
part that provides windows, buttons, and menus. The Cocoa lane is a full backend,
not a sketch. `MacosBackend` sits behind the `cocoa-backend` feature and builds real
AppKit controls. It has Retina screenshots for almost the whole example set, live
contract tests in `crates/native-gui/tests/cocoa_contracts.rs`, automatic container
layout (`plan_flow`), and a `macos-verify` workflow so you can check that it compiles
from Windows or Linux without owning a Mac. One gap is deliberate: Cocoa reports `vulkan_surface`
unavailable through the GPU surface capability contract and returns
`UnsupportedCapability("vulkan_surface")` when you create a `VulkanCanvas`; native Metal
surfaces exist via `WidgetKind::MetalCanvas`, `metal_surface`, and `Ui::metal_canvas_handle`.
See the [CAP-026 decision record](../../docs/decisions/cap-026-gpu-surface-contract.md).

Read the chapter as a tour and a runbook. AppKit is written in Objective-C, a
different language from Rust, so the backend uses the `objc2` crate to send it
messages. You will see how that works; why AppKit measures y from the *bottom* of the
window while the shared model measures from the top; how **delegates** (helper
objects AppKit calls when something happens) save events in a queue instead of
calling your code mid-action; how `plan_flow` and `plan_split` lay out children; and
where support stops on purpose.

<!-- ANECDOTE: Chris, add a real story about a Cocoa-only failure (coordinates, main-thread, or notarization) that Mock could not have caught -->


## 1. Status and Evidence Discipline

The repository's convention for the macOS lane is uncompromising: **no claims the matrix does
not show.**

```mermaid
flowchart TD
    subgraph Shared["Backend Agnostic Model (crates/native-gui-core)"]
        UI["Ui<MacosBackend>"]
        SPEC["WidgetSpec & WidgetKind"]
        EVQ["UiEvent Queue"]
    end

    subgraph CocoaLane["Cocoa Backend (crates/native-gui-cocoa/src/lib.rs)"]
        MB["MacosBackend"]
        PUMP["pump_native_events()"]
        BRIDGED["Thread-Local BRIDGED_EVENTS"]
        BRIDGES["ObjC Bridges:
        - NativeGuiActionTarget
        - NativeGuiWindowDelegate
        - NativeGuiTableBridge
        - NativeGuiAppearanceObserver"]
    end

    subgraph AppKit["macOS AppKit & OS Substrate"]
        NSAPP["NSApplication (NSApp)"]
        RUNLOOP["NSRunLoop (kCFRunLoopDefaultMode)"]
        VIEWS["Native NSViews / NSWindows:
        - NSWindow, NSButton, NSTextField
        - NSSlider, NSStepper, NSProgressIndicator
        - NSScrollView + NSTableView / NSOutlineView
        - NativeGuiCanvasView (drawRect:)"]
        NOTIF["NSDistributedNotificationCenter"]
    end

    UI -->|create / attach / set_*| MB
    MB -->|alloc / init / msg_send!| VIEWS
    VIEWS -->|action: / delegate callbacks| BRIDGES
    NOTIF -->|system appearance notification| BRIDGES
    BRIDGES -->|push_bridged_event| BRIDGED
    RUNLOOP -->|nextEventMatchingMask:...| NSAPP
    NSAPP -->|sendEvent:| VIEWS
    PUMP -->|drain_bridged_events| BRIDGED
    BRIDGED -->|enqueue| EVQ
    EVQ -->|poll_event / wait_event| UI
```

*Figure 21.1: Architecture of the Cocoa backend — AppKit views invoke Objective-C bridge callbacks that stage raw events into a thread-local FIFO queue, drained during event pump cycles into the shared UiEvent queue.*

The operational reality of the backend is summarized in Table 21.1:

| Aspect | State | Backlog Anchor |
|---|---|---|
| Backend module | `crates/native-gui-cocoa/src/lib.rs`, gated by `cfg(target_os = "macos")` + `features = ["cocoa-backend"]` | `B-178` |
| Dependencies | `objc2 = "0.6.4"`, `objc2-foundation = "0.3.2"`, `objc2-app-kit = "0.3.2"` (migrated in `B-632`; deprecated `cocoa`/`objc` removed) | `B-150`, `B-632` |
| Widget coverage | Cocoa core and collection controls map to native views; support remains capability-specific, with current gaps listed in the testing matrix | `MATRIX-007`, `B-719` |
| Evidence level | `MATRIX-007` records compile checks, headless unit/bridge suites, live AppKit contract tests (`crates/native-gui/tests/cocoa_contracts.rs`), and 73/76 screenshot examples captured (96.1%) | `MATRIX-007`, `B-645`, `B-976`, `B-1155` |
| Parity gate | Core verified on Apple Silicon; only one Vulkan cell (`gui_widget_vulkan_canvas`) remains unsupported while `gui_gpu_paint` is captured via `MetalCanvas` (73/76 captures, 96.1%) | `MATRIX-007`, `B-976`, `B-1155` |
| Documentation | `docs/platforms/macos.md` (normative spec, AppKit mappings, test plan, bounty ledger) | `B-152` |

When documentation or release notes state that a control is supported on macOS, it means the
code compiles cleanly against the Apple SDK and exercises verified unit bridges and live contract
assertions — not that every edge case of macOS rendering has reached visual screenshot sign-off.

**What changed in October 2026.** Early Mac screenshots looked wrong in ways a
test could not explain away: containers did not flow their children into rows or
columns, split panes did not sit side by side, and text-only toolbar buttons showed
empty circles. A round of fixes that month
brought the Mac lane in line with the others:
- **Automatic container flow (`plan_flow`)**: AppKit containers now stack children vertically or horizontally with default 8 px spacing, cross-axis fill, and dynamic reflow on resize.
- **Proportional split panes (`plan_split`)**: `NSSplitView` defaults to side-by-side orientation and computes pane frames around native divider thickness.
- **Native surface boundaries**: Empty collection scroll views and text areas configure `NSBezelBorder`, while `Canvas` receives a soft `NSShadow` document boundary against white window backgrounds.
- **Toolbar affordances and SF Symbols**: Stock icon roles resolve to macOS system SF Symbols; text-only tools get push-button bezels without empty circular placeholders.
- **Compound SpinBox architecture**: A compound `NSView` wrapper couples an `NSTextField` and an `NSStepper` with bidirectional value synchronization.
- **TreeView outline reload**: Indented text automatically converts to hierarchical `TreeItem` nodes, immediately expanded via `reloadData`.
- **Shared layout fixes**: Hidden widgets take zero layout volume (`Display::None`), and tab strips maintain an enforced height floor (`MIN_TABS_HEIGHT = 30.0 pt`) preventing collapse.

Section 7 shows how each of these works.

---

## 2. Complete AppKit Control Mapping

`MacosBackend::create_widget` inspects the incoming `WidgetSpec` and constructs the matching
native AppKit view hierarchy in `create_native_view`. Table 21.2 specifies the complete
exhaustive mapping across all 34 `WidgetKind` variants:

| `WidgetKind` | Native AppKit Control & Key Selectors | Operational Notes |
|---|---|---|
| `Window` | `NSWindow`<br>`initWithContentRect:`<br>`styleMask:backing:defer:`<br>(`Titled`, `Closable`, `Miniaturizable`, `Resizable`) | Sets `setReleasedWhenClosed:NO`; wires `NativeGuiWindowDelegate` for close and resize notifications. |
| `Container` | `NSView`; wrapped by `NSScrollView` when scrolling is enabled<br>`setDocumentView:`, axis-specific scroller policies | Keeps the container as the document view; its extent follows child frames while the shared top-left frame model is retained. |
| `Button` | `NSButton`<br>`setBezelStyle:`<br>`NSRoundedBezelStyle` | Wires `NativeGuiActionTarget` with `nativeGuiHandleAction:` to emit `UiEvent::Clicked`. |
| `Checkbox` | `NSButton`<br>`setButtonType:`<br>`NSButtonTypeSwitch` (3) | Translates boolean state to `NSControlStateValueOn` (1) / `Off` (0). |
| `RadioButton` | `NSButton`<br>`setButtonType:`<br>`NSButtonTypeRadio` (4) | Uses AppKit radio button cell styling; mutual exclusion managed via application logic. |
| `Label` | `NSTextField`<br>`setEditable:NO`, `setDrawsBackground:NO`,<br>`setBezeled:NO`, `setSelectable:NO` | Standard read-only static text display; supports theme font and foreground colors. |
| `TextInput` | `NSTextField`<br>`setEditable:YES`, `setBezeled:YES` | Single-line editable field; supports auto-completion via `NativeGuiCompletionDelegate` (INPUT-001c). |
| `TextArea` | `NSScrollView` + `NSTextView`<br>`setDocumentView:`,<br>`setHasVerticalScroller:YES` | Multi-line text editor inside scrollable viewport; UTF-16 selection clamping (FS-312). |
| `Slider` | `NSSlider`<br>`setMinValue:`, `setMaxValue:`,<br>`setDoubleValue:`, `setAltIncrementValue:` | Horizontal continuous or discrete trackbar control. |
| `SpinBox` | `NSView` wrapper holding `NSTextField` + `NSStepper`<br>`setMinValue:`, `setMaxValue:`,<br>`setIncrement:`, `setDoubleValue:` | Value field plus stepper arrows (B-650); the two stay in sync both ways. |
| `ProgressBar` | `NSProgressIndicator`<br>`setIndeterminate:NO`,<br>`setMinValue:0.0`, `setMaxValue:100.0` | Determinate progress bar; animated via `setDoubleValue:`. |
| `ComboBox` | `NSComboBox`<br>`setNumberOfVisibleItems:10`,<br>`addItemWithObjectValue:` | Dropdown combo selector; populates items from `data_list_items`. |
| `Tabs` | `NSTabView`<br>`addTabViewItem:`,<br>`selectTabViewItemAtIndex:` | Tabbed notebook; child containers added via `attach_view` become page views. Selected index is bounds-checked against `numberOfTabViewItems` before dispatch to avoid uncatchable `NSRangeException` (B-1017). |
| `Image` | `NativeGuiImageView` (`NSImageView`)<br>`setImageScaling:`, custom `drawRect:` for `Cover`, `addGestureRecognizer:` | Custom subclass with click/double-click gesture recognizers; `Cover` uses a centered source crop. |
| `DatePicker` | `NSDatePicker`<br>`setDateValue:`,<br>`NSDateFormatter ("yyyy-MM-dd")` | Calendar/text date input formatted according to ISO 8601 strings. |
| `LinkLabel` | `NSButton`<br>`setBordered:NO`, `setAttributedTitle:`,<br>`NSWorkspace.openURL:` | Unbordered button with link color and underline (B-651); clicks open the registered URL in default browser and emit `UiEvent::LinkActivated`. |
| `Separator` | `NSBox`<br>`setBoxType:NSBoxSeparator` (2) | Standard horizontal dividing rule. |
| `GroupBox` | `NSBox`<br>`setTitle:`, `setBoxType:NSBoxPrimary` | Titled frame border grouping related controls with native Aqua insets. |
| `SplitPane` | `NSSplitView`<br>`initWithFrame:`, `setDividerStyle:` | Movable splitter container; lays out two resizable child panes. |
| `FileChooserDialog` | `NSButton` → `NSOpenPanel`<br>`runModal`, `setCanChooseFiles:`,<br>`setCanChooseDirectories:` | Button triggers modal `NSOpenPanel` / `NSSavePanel`; emits `SelectionChanged`. |
| `AlertDialog` | `NSButton` → `NSAlert`<br>`setAlertStyle:`,<br>`addButtonWithTitle:`, `runModal` | Button triggers modal alert dialog; styled according to `AlertLevel`. |
| `Toolbar` | `NSView` + `NSToolbar`<br>`[window setToolbar:]`,<br>`NSToolbarDelegate` | Window-owned toolbar; view serves as layout anchor; tool icons use SF Symbols with named-image fallbacks; text-only tools get a titled bezel (B-651). |
| `Canvas` | `NativeGuiCanvasView` (`NSView`)<br>`isFlipped:YES`, `drawRect:`,<br>pointer & tracking callbacks | Custom drawing view; renders `CanvasScene` and `CanvasSurface`, and stages logical-coordinate pointer events for canvas tools. |
| `ListView` | `NSScrollView` + `NSTableView`<br>Driven by `NativeGuiTableBridge`<br>(`NSTableViewDataSource`) | Single-column list with selection and drag/drop support. |
| `DataList` | `NSScrollView` + `NSTableView`<br>Driven by `NativeGuiTableBridge`<br>(`NSTableViewDataSource`) | Multi-column list with `ColumnSpec` headers and arbitrary rows. |
| `DataGrid` | `NSScrollView` + `NSTableView`<br>`setGridStyleMask:`<br>`NS_TABLE_GRID_LINES`,<br>`setHasHorizontalScroller:YES` | Tabular data grid with string matrix or virtual `DataGridModel`. |
| `TreeView` | `NSScrollView` + `NSOutlineView`<br>Driven by `NativeGuiTableBridge`<br>(`NSOutlineViewDataSource`) | Hierarchical outline view with expandable tree nodes; indented `text` builds tree when no `tree_items` given; starts fully expanded (B-650). |
| `VulkanCanvas` | *None*<br>*Returns typed error* | Reports no `vulkan_surface` capability and returns `Err(GuiError::`<br>`UnsupportedCapability(`<br>`"vulkan_surface"))`; Vulkan-to-Metal bridge (M17) planned; native Metal uses `WidgetKind::MetalCanvas`. |
| `MetalCanvas` | `NSView` + `CAMetalLayer` + `MTLDevice`<br>`metal_canvas_handle`, `draw_demo_cube` | Native Apple Silicon Metal surface (B-1155): `Ui::metal_canvas_handle` returns `NSView`, `CAMetalLayer`, and `MTLDevice` pointers. |
| `ColorDialog` | `NSButton` + shared `NSColorPanel`<br>Target-action opens panel;<br>`changeColor:` | Push button that opens shared color panel. Emits live `ColorChanged`, then one `ColorSelected` on panel close (B-691). |
| `FontDialog` | `NSButton` + shared `NSFontPanel`<br>Target-action opens panel;<br>`changeFont:` | Push button that opens shared font panel. Emits live `FontChanged`, then one `FontSelected` on panel close (B-691). |
| `Calendar` | `NSDatePicker`<br>(`NSDatePickerStyle`<br>`ClockAndCalendar`)<br>`NSDatePickerElementFlag`<br>`YearMonthDay`, `setDateValue:`,<br>`setMinDate:` / `setMaxDate:` | Graphical date-only calendar (no clock/time elements); emits `CalendarDateSelected` on selection, `CalendarMonthChanged` on month crossing; multi-date selection is a typed refusal (B-716). |
| `RichText` | `NSScrollView` + `NSTextView`<br>`NativeGuiRichTextDelegate`,<br>`apply_rich_text_runs` with<br>`NSMutableAttributedString` | Styled-run editor (MD-003a, B-798) configured for rich-text editing with bold, italic, underline, strikethrough, foreground, and background colors. |
| `MultiSelect` | `NSScrollView` + `NSTableView`<br>Driven by `NativeGuiTableBridge`<br>(`NSTableViewDataSource`) | Multi-select collection control without headers; multiple selection enabled by default (B-1437); emits `MultiSelectionChanged`. |

Every one of the 34 `WidgetKind` variants is accounted for — with full native AppKit mappings across controls, dialogs, collections, and GPU surfaces. Unknown future kinds degrade safely to a plain `NSView`.

| macOS · Cocoa |
|:---:|
| [![Cocoa GroupBox framing child controls on macOS](../../docs/screenshots/macos/widgets/gui_widget_group_box.png)](../../docs/screenshots/macos/widgets/gui_widget_group_box.png)<br><sub>Cocoa NSBox Frame</sub> |

*Figure 21.2: An NSBox titled frame grouping child controls on macOS (gui_widget_group_box), showing native title header positioning and Aqua container bounds.*

---

## 3. Event-Bridge Architecture

AppKit's communication model relies heavily on Objective-C target/action selectors and delegate
protocols. Because Rust closures and traits cannot be directly passed as Objective-C function
pointers without formal FFI dispatchers, `MacosBackend` registers eleven runtime Objective-C
classes through a crate-local `ClassDecl` builder over `objc2::runtime::ClassBuilder`.

### 3.1 The Registered Bridge Classes

The backend registers eleven runtime classes covering delegates, observers, targets, and view subclasses:

1. **`NativeGuiActionTarget`**:
   Inherits from `NSObject`. Implements action selectors invoked by control clicks:
   - `nativeGuiHandleAction:(id)sender`: Decodes `nativeGuiKind` ivar. For standard buttons, emits
     `UiEvent::Clicked`. For menu items, emits `UiEvent::MenuItemSelected`. For link labels,
     looks up registered target URLs and emits `UiEvent::LinkActivated`. For file dialogs,
     launches `NSOpenPanel` and emits `UiEvent::SelectionChanged`.
   - `validateToolbarItem:(id)item -> BOOL`: Evaluates dynamic toolbar item enablement based on
     the internal `ToolbarWiring` registry.

2. **`NativeGuiPickerTarget`**:
   Inherits from `NSObject`. Bridges `NSColorPanel` (`changeColor:`) and `NSFontPanel` (`changeFont:`)
   callbacks into live `ColorChanged` and `FontChanged` events, followed by final selection events on close.

3. **`NativeGuiWindowDelegate`**:
   Inherits from `NSObject`. Conforms to `NSWindowDelegate`:
   - `windowWillClose:(id)notification`: Reads `nativeGuiWidgetId` ivar and posts `UiEvent::WindowClosed`.
   - `windowDidResize:(id)notification`: Reads the new window content frame bounds and posts
     `UiEvent::WindowResized { widget_id, width, height }`.

4. **`NativeGuiTableBridge`**:
   The workhorse for collection widgets (`ListView`, `DataList`, `DataGrid`, `TreeView`).
   Implements both `NSTableViewDataSource` / `NSTableViewDelegate` and
   `NSOutlineViewDataSource` / `NSOutlineViewDelegate`:
   - `numberOfRowsInTableView:` / `tableView:objectValueForTableColumn:row:`: Serves flat and grid data.
   - `apply_row_delta` support: Executes incremental row mutations (insertions, deletions, and in-place splices) via localized index sets and `reloadDataForRowIndexes:columnIndexes:` or `insertRowsAtIndexes:withAnimation:`, avoiding $O(N)$ full table reconstruction.
   - `tableViewSelectionDidChange:`: Translates selection changes into `UiEvent::SelectionChanged`
     or `UiEvent::MultiSelectionChanged`.
   - `tableView:heightOfRow:`: Applies custom per-row height overrides (`set_data_grid_row_height`).
   - `outlineView:numberOfChildrenOfItem:` / `outlineView:child:ofItem:` / `outlineView:isItemExpandable:`:
     Walks flattened hierarchical tree forests.
   - `tableView:pasteboardWriterForRow:` / `acceptDrop:`: Implements inter-row drag and drop via
     custom `rs.nativegui.table-row` pasteboard items.

5. **`NativeGuiRichTextDelegate`**:
   Inherits from `NSObject`. Conforms to `NSTextViewDelegate`, intercepting text storage edits to emit
   `TextChanged` and preserve styled formatting runs.

6. **`NativeGuiToolbarDelegate`**:
   Inherits from `NSObject`. Dispatches toolbar item activations and mode toggles.

7. **`NativeGuiCompletionDelegate`**:
   Inherits from `NSObject`. Coordinates auto-completion choices for single-line text entries.

8. **`NativeGuiAppearanceObserver`**:
   Observes distributed system notifications (`AppleInterfaceThemeChangedNotification`). Reads
   `[NSApp effectiveAppearance]` and posts `UiEvent::ThemeChanged { mode }` when the user
   switches macOS system appearance between Light and Dark mode (CAP-004c).

9. **`NativeGuiDisplayObserver`**:
   Observes `NSApplicationDidChangeScreenParametersNotification` to handle Retina scale changes and
   multi-monitor display arrangement changes.

10. **`NativeGuiCanvasView`**:
    Subclasses `NSView` with an overridden `drawRect:` and flipped coordinates (`isFlipped -> YES`)
    to execute scene drawing instructions and forward mouse/keyboard events.

11. **`NativeGuiImageView`**:
    Subclasses `NSImageView` with double-click gesture recognition, emitting
    `UiEvent::Activated { widget_id, index: None }`.

### 3.2 The Staged Bridged Event Queue

Objective-C callbacks are triggered directly by AppKit inside its internal call stacks.
Mutating `MacosBackend` directly from inside an `extern "C"` callback would violate Rust's
aliasing rules (requiring an illegal re-entrant `&mut MacosBackend` borrow while the main loop
holds one).

To resolve this safely, all native callbacks dispatch into a thread-local FIFO queue:

```rust
thread_local! {
    static BRIDGED_EVENTS: RefCell<VecDeque<UiEvent>> = RefCell::new(VecDeque::new());
}

fn push_bridged_event(event: UiEvent) {
    BRIDGED_EVENTS.with(|queue| queue.borrow_mut().push_back(event));
}

fn drain_bridged_events() -> Vec<UiEvent> {
    BRIDGED_EVENTS.with(|queue| queue.borrow_mut().drain(..).collect())
}
```

During each iteration of the main loop, `MacosBackend::pump_native_events` executes:

```rust
fn pump_native_events(&mut self) {
    unsafe {
        loop {
            let event = self.app.nextEventMatchingMask_untilDate_inMode_dequeue_(
                u64::MAX, // NSEventMaskAny
                NSDate::distantPast(nil),
                self.run_loop_mode,
                NO,
            );
            if event == nil {
                break;
            }
            NSApplication::sendEvent_(self.app, event);
        }
    }
    for event in drain_bridged_events() {
        self.events.push_back(event);
    }
}
```

This staging completely separates AppKit's internal Objective-C dispatch stack from the
application's event consumer loop.

| macOS · Cocoa |
|:---:|
| [![Native NSTextField single-line entry with macOS focus ring](../../docs/screenshots/macos/widgets/gui_widget_text_input.png)](../../docs/screenshots/macos/widgets/gui_widget_text_input.png)<br><sub>Cocoa NSTextField Input</sub> |

*Figure 21.3: A native NSTextField single-line entry with macOS focus ring; text changes and action delegates feed events into the staged bridged event queue (gui_widget_text_input).*

---

## 4. Worked Event Trace: Anatomy of a Button Click

To understand how high-level application events emerge from native platform execution, let us
trace a complete button click from the physical mouse click to application dispatch:

```
[User clicks mouse over Button]
       │
       ▼
 1. macOS WindowServer generates low-level NSEvent (type NSEventTypeLeftMouseDown / LeftMouseUp)
       │
       ▼
 2. MacosBackend::pump_native_events() calls nextEventMatchingMask:...
    NSApplication::sendEvent_ routes event to target NSWindow
       │
       ▼
 3. NSWindow dispatches event through view hierarchy to NSButton
    NSButton evaluates hit-test, triggers button highlight animation, and detects valid mouse-up
       │
       ▼
 4. NSButton invokes its registered target/action:
    [target nativeGuiHandleAction:button]
       │
       ▼
 5. Objective-C runtime enters extern "C" fn handle_action(this, _cmd, sender)
    - Reads ivar "nativeGuiKind" == ACTION_KIND_CLICKED
    - Reads ivar "nativeGuiFirstId" == 42 (the WidgetId)
    - Constructs UiEvent::Clicked { widget_id: WidgetId(42) }
    - Calls push_bridged_event(...)
       │
       ▼
 6. Event enters thread-local BRIDGED_EVENTS FIFO
    handle_action returns control to AppKit
       │
       ▼
 7. nextEventMatchingMask finishes; pump_native_events drains BRIDGED_EVENTS:
    MacosBackend.events.push_back(UiEvent::Clicked { widget_id: WidgetId(42) })
       │
       ▼
 8. Ui::run_until_closed_with invokes registered callbacks:
    - Registered callbacks (on_window_close, on_menu_item_selected, ...)
      run first for their own events
    - General event handler receives UiEvent::Clicked
```

Notice the key architectural properties of this pipeline:
- **Zero re-entrancy deadlock**: The application's event handler does not execute inside the
  AppKit `handle_action` callback.
- **Natural batching**: Multiple events produced during a single native pump pass (such as a
  resize notification followed by a repaint request) preserve their exact relative ordering.
- **Main-thread execution**: All phases execute on the main thread, satisfying AppKit's strict
  thread affinity requirements.

---

## 5. Memory Management and Runtime Lifetimes

Programming AppKit from Rust introduces a sharp boundary between Rust's affine type system and
Objective-C's reference-counted object graph. Mishandling this boundary results in either memory
leaks or catastrophic segmentation faults.

### 5.1 The Weak Reference Trap

In AppKit, `NSControl::setTarget:`, `NSWindow::setDelegate:`, `NSTableView::setDataSource:`, and
`NSTableView::setDelegate:` **do not retain** their assigned objects. They store weak or raw
pointers. If the Rust backend creates an `NativeGuiActionTarget` or `NativeGuiTableBridge` and immediately
allows it to fall out of scope, AppKit is left holding a dangling pointer. The next user click
will invoke a method on freed memory, crashing the process with `EXC_BAD_ACCESS`.

To enforce lifetime safety, `MacosBackend` stores every allocated bridge object inside its
internal collections:

```rust
struct NativeWidget {
    view: id,
    kind: WidgetKind,
    parent: Option<WidgetId>,
    frame: Frame,
    /// Retained Objective-C target (buttons) or delegate (windows) object;
    /// AppKit stores targets and delegates weakly.
    event_object: Option<id>,
}
```

When a button is created:
1. `make_action_target` allocates an `NativeGuiActionTarget` with retain count +1.
2. `NSButton::setTarget_` sets the target pointer on the button.
3. The pointer is stored in `NativeWidget.event_object`.
4. When `MacosBackend::remove_widget` or `MacosBackend::drop` runs, it calls
   `release_object(event_object)`.

### 5.2 Outline View Node Identities

`NSOutlineView` requires that each node item returned by its data source have a stable object
identity that survives across outline view queries. Passing temporary boxed numbers causes
AppKit's internal node cache to fail comparison checks (`isEqual:`), breaking expansion state.

`CollectionEntry` maintains a retained pool of `NSNumber` instances:

```rust
pub struct CollectionEntry {
    view: id,
    rows: CollectionRows,
    identities: Vec<id>, // Retained NSNumber objects
    // ...
}
```

Whenever the tree model updates, old identities are released, and a contiguous array of
retained `NSNumber`s is generated. When the widget is destroyed, `entry.release_identities`
cleanly decrements the retain counts.

---

## 6. Coordinate Space Reconciliation

A classic pitfall when porting GUI applications between Windows/Linux and macOS is coordinate
systems:
- **Win32 & GTK4**: The coordinate origin `(0, 0)` is at the **top-left** of the container,
  with Y increasing **downward**.
- **macOS AppKit**: By default, `NSView` uses a Cartesian coordinate space where `(0, 0)` is at
  the **bottom-left** of the window, with Y increasing **upward**.

If child views were positioned directly using top-left coordinates on macOS, user interfaces
would render upside-down, with headers at the floor and status bars at the ceiling.

`MacosBackend` reconciles this difference through two complementary techniques:

### 6.1 Dynamic Frame Flipping in `apply_frame`

For standard native controls (`NSButton`, `NSTextField`, etc.), `MacosBackend::apply_frame`
queries the height of the parent view and performs dynamic Y-inversion:

```rust
fn apply_frame(&mut self, widget_id: WidgetId) {
    let Some(entry) = self.widgets.get(&widget_id) else { return; };
    let (view, kind, frame, parent) = (entry.view, entry.kind, entry.frame, entry.parent);
    let size = NSSize::new(frame.width as f64, frame.height as f64);

    unsafe {
        if kind == WidgetKind::Window {
            NSWindow::setContentSize_(view, size);
            NSWindow::setFrameOrigin_(view, NSPoint::new(frame.x as f64, frame.y as f64));
            return;
        }

        NSView::setFrameSize(view, size);
        let origin = match parent {
            Some(parent_id) => match self.parent_height(parent_id) {
                Some(parent_height) => NSPoint::new(
                    frame.x as f64,
                    parent_height - frame.y as f64 - frame.height as f64,
                ),
                None => NSPoint::new(frame.x as f64, frame.y as f64),
            },
            None => NSPoint::new(frame.x as f64, frame.y as f64),
        };
        NSView::setFrameOrigin(view, origin);
    }
}
```

### 6.2 Flipped Canvas Views

For the retained vector `Canvas` (`NativeGuiCanvasView`), computing Y-inversion for every primitive
path, line, and bezier arc would introduce substantial runtime overhead and complicate text
rendering. Instead, `NativeGuiCanvasView` overrides AppKit's `isFlipped` selector:

```rust
extern "C" fn canvas_is_flipped(_this: &Object, _cmd: Sel) -> BOOL {
    YES
}
```

Returning `YES` causes AppKit to invert the graphics context coordinate space for that view,
aligning `(0, 0)` at the top-left so `CanvasScene` display lists can replay verbatim without
coordinate modification.

Raster `CanvasSurface` blits and scene-embedded images are a separate path: AppKit's
`NSImage::drawInRect` still follows the view's flipped CTM, so the Cocoa backend must pass
`respectFlipped: YES` (see `draw_canvas_surface` / `nsimage_draw_should_respect_flipped`).
Without that flag, top-left RGBA rows appear at the bottom of the view — the bug that made
`gui_drawing_board` look upside-down on macOS while Linux/Win32/Web stayed upright. Cover-fit
`Image` tiles use the same contract (`NativeGuiImageView` is flipped and its Cover draw respects
it;).

The same flipped view converts `NSEvent.locationInWindow` into local coordinates before it
stages `PointerDown`, `PointerMove`, and `PointerUp` in the Cocoa bridge queue. Mouse-drag
callbacks continue a stroke outside the original press point; a tracking area reports movement
while the pointer hovers over the canvas. The `gui_drawing_board` shell consumes those shared events,
updates its raster document, then calls `set_canvas_surface` to request a redraw. The Cocoa
backend unit-tests the `respectFlipped` contract and the selector registration; live Mac
acceptance must still confirm that a drag changes captured canvas pixels and that gallery
captures of Drawing Board / Photo Gallery stay upright after re-capture.

---

## 7. Modern AppKit Convergence: Container Flow and Control Realization

Before the Wave 5 and Wave 6 convergence passes, macOS controls exhibited subtle presentation
defects: children of unconfigured containers clustered at `(20, 20)`, split views stacked panes
vertically rather than side-by-side, empty scrollable views visually dissolved against macOS's white
window background, and compound controls like spin boxes lacked an input field.

The backend resolves these gaps with a set of modular convergence mechanisms implemented in
`crates/native-gui-cocoa/src/lib.rs`:

### 7.1 Automatic Container Flow Layout (`plan_flow`)

Because AppKit provides no built-in box layout engine, `MacosBackend` implements `plan_flow`, an
automatic layout planner mirroring Win32's `layout_plan`:

```rust
fn plan_flow(
    children: &[FlowChild],
    params: FlowParams,
    available: Option<(i32, i32)>,
) -> (Vec<(WidgetId, Frame)>, (i32, i32))
```

Key invariant properties of `plan_flow`:
1. **Flow Rhythm and Insets**: Defaults to an 8 px inter-widget gap (`FLOW_GAP = 8`) and obeys
   developer-specified `set_container_gap` and `set_container_padding`. For `GroupBox` controls,
   it injects a 24 px title band inset (`GROUPBOX_TITLE_INSET = 24`) so child controls lay out below
   the native titled bezel.
2. **Axis Progression and Cross Fill**: Supports vertical column stacking (default) and horizontal
   row progression (`ContainerDirection::Horizontal`). Child containers, separators, and collection
   views (`ListView`, `DataGrid`, `TreeView`, `Canvas`) automatically stretch to fill the container's
   inner cross-axis dimension unless assigned an explicit width or height.
3. **Proportional Shrink**: When total child requirements exceed available container bounds,
   `plan_flow` proportionally compresses flexible elements down to their minimum dimension,
   preventing visual clipping or boundary overrun.
4. **Decoupled Layout Authority (Anchoring)**: When an application uses `Ui::compute_layout` (or
   assigns an explicit position), `child.anchored` is set. `plan_flow` bypasses anchored views,
   preventing double-layout jitter between the layout engine's multi-root output and AppKit's native flow.
5. **Win32 Parity for `(0, 0)`**: In accordance with the Win32 parity convention, assigning
   position `(0, 0)` is treated as unanchored. This permits declarative container layouts to flow
   organically without requiring manual geometry coordinates.

### 7.2 Proportional Split-View Pane Ratios (`plan_split`)

AppKit's `NSSplitView` defaults to horizontal dividers (`isVertical == NO`), stacking panes
vertically. This is the inverse of GTK4 `GtkPaned` and Win32 split controls, which default to
side-by-side panes.

The Cocoa backend normalizes split behavior via `plan_split`:

<!-- sample: standalone crate=native-gui -->
```rust
fn plan_split(extent: i32, divider: i32, ratio: u8) -> (i32, i32) {
    let free = (extent - divider.max(0)).max(2);
    let first = (free * i32::from(ratio.min(100)) / 100).clamp(1, free - 1);
    (first, free - first)
}
```

- During view initialization, `MacosBackend` sends `setVertical:YES` unless the caller explicitly
  selects `ContainerDirection::Vertical`.
- Pane geometry is calculated by subtracting AppKit's native `dividerThickness` from the total
  split extent, distributing the remaining free points according to the container's split ratio
  (defaulting to 50/50).
- Layout ownership is preserved: the `SplitPane` retains exclusive ownership over child pane frames,
  preventing outer layout passes from collapsing pane boundaries.
- **Continuous Divider Tracking (`SplitPaneMoved`)**: The split view attaches an internal `NSSplitViewDelegate` implementing `splitViewDidResizeSubviews:`. When the user drags the divider bar, AppKit calls the delegate, which calculates the leading pane's extent along the split axis and posts `UiEvent::SplitPaneMoved { widget_id, position, extent }` to the event queue. Event dispatch is decoupled from the delegate callback, preventing reentrant layout oscillations while enabling dynamic multi-pane reflow (as demonstrated in `gui_photo_gallery` grid wrapping).

### 7.3 Surface Boundary Realization: `NSBezelBorder` and `NSShadow`

On modern macOS, `windowBackgroundColor` renders as pure white (`#FFFFFF`) in Light appearance.
Because AppKit's `NSScrollView` defaults to `NSNoBorder`, empty collection views (`DataList`,
`ListView`, `DataGrid`, `TreeView`) and `TextArea` widgets appeared as blank white expanses without
visible edges or structure.

To restore native affordances:
- The backend configures `[scroll_view setBorderType:NSBezelBorder]` across all collection scroll
  views and multi-line text areas. This applies the standard subtle macOS inset border used in
  native AppKit applications.
- For `Canvas` (`NativeGuiCanvasView`), drawing a hard bezel would interfere with custom drawing contexts.
  Instead, the backend applies an `NSShadow` soft document page drop shadow, adopting macOS
  Preview's document idiom to delineate canvas boundaries without mutating a single pixel of the
  underlying drawing buffer.

### 7.4 Native SF Symbols and Text Toolbar Affordances

macOS toolbars rely on system icons and native button bezels. The October fixes did two things:
- The backend maps standard stock art roles (`New`, `Open`, `Save`, `Preferences`, `Delete`) directly
  to macOS SF Symbol identifiers (`square.and.pencil`, `folder`, `square.and.arrow.down`,
  `gearshape`, `trash`) via `[NSImage imageWithSystemSymbolName:accessibilityDescription:]`,
  falling back gracefully to named system assets.
- Bordered `NSToolbarItem` controls configured with `ToolDisplay::TextOnly` previously rendered as
  empty circular placeholders. The backend now sets `[item setTitle:label]`, prompting AppKit to
  render an authentic titled push-button bezel.
- Toolbars composed exclusively of text tools dynamically switch to
  `NSToolbarDisplayModeIconOnly`, preventing AppKit from repeating the button title as an
  unnecessary duplicate caption underneath.

### 7.5 Compound `SpinBox` Wrapper Architecture

AppKit provides `NSStepper` (up/down arrow buttons) but lacks a built-in combined numeric entry
control analogous to Windows `UPDOWN_CLASS` or GTK `GtkSpinButton`.

`MacosBackend` solves this via a compound view wrapper (`compose_spin_box`):
- **Host View**: An `NSView` wrapper embeds an `NSTextField` (companion) and an `NSStepper`
  (`SPIN_STEPPER_WIDTH = 19` pt) side by side.
- **Natural Sizing**: `spin_box_natural_size` queries the text field's fitting size and adds the
  stepper width, ensuring the composite control scales naturally with system typography.
- **Bidirectional Synchronization**: Stepper action events update the text field string, while
  text field edits parse and clamp integer input, keeping the stepper's internal double value
  in continuous synchronization.

### 7.6 `TreeView` Outline Data Source Reload

`NSOutlineView` requires a structured hierarchical data source. When callers supply indented
text instead of an explicit `TreeItem` graph:
- `tree_items_from_text` parses indentation levels into nested `TreeItem` nodes, matching GTK4 and
  Win32 tree view behavior.
- Immediately following data source binding, `MacosBackend` invokes `reloadData` followed by
  recursive `expandItem:expandChildren:YES`. This guarantees that tree hierarchies are fully
  populated and expanded upon initial window display.

### 7.7 Shared Layout Invariants 

In parallel with Cocoa-specific fixes, Wave 6 established two core invariants in the shared layout
engine (`crates/native-gui-core/src/ui.rs`):
- **Dynamic Visibility Pruning**: When a widget is hidden (`Ui::hide` or `set_visible(false)`),
  its layout style is updated to `display: Display::None`, and `Ui::compute_layout` clamps its
  bounding box to `(0, 0)`. Hidden controls consume zero layout volume and cause zero displacement
  to adjacent siblings.
- **Tab Strip Minimum Height Floor**: Childless `Tabs` widgets or tabs hosting empty container
  pages enforce `MIN_TABS_HEIGHT = 30.0` pt, preventing the tab header from collapsing to zero
  height and displacing subsequent controls.

| macOS · Cocoa |
|:---:|
| [![Native NSPopUpButton dropdown on macOS](../../docs/screenshots/macos/widgets/gui_widget_combo_box.png)](../../docs/screenshots/macos/widgets/gui_widget_combo_box.png)<br><sub>Cocoa NSPopUpButton Dropdown</sub> |

*Figure 21.4: A native ComboBox dropdown on macOS with system disclosure styling and pop-up menu realization (gui_widget_combo_box).*

---

## 8. The Modern `objc2` Architecture and Lifetime Safety

Earlier, `MacosBackend` completed its full migration to the modern `objc2` ecosystem,
eliminating the legacy and unmaintained `cocoa` (v0.26) and `objc` (v0.2) crates:

```toml
[target.'cfg(target_os = "macos")'.dependencies]
objc2 = "0.6.4"
objc2-foundation = { version = "0.3.2", features = [
    "NSArray", "NSGeometry", "NSNotification", "NSString", "NSThread", "NSValue",
] }
objc2-app-kit = { version = "0.3.2", features = [
    "NSAlert", "NSApplication", "NSButton", "NSTextField", "NSSlider", "NSTabView",
    "NSTableView", "NSOutlineView", "NSToolbar", "NSBox", "NSSplitView",
] }
```

### 8.1 Key Architectural Benefits of `objc2`

1. **Strong Type Safety**: Replaces unchecked untyped `msg_send!` invocations with typed methods
   and protocols (`objc2-app-kit`). Selector typos and parameter count mismatches become compile
   errors rather than runtime `unrecognized selector sent to instance` crashes.
2. **Automatic ARC Integration**: Modern `Retained<T>` references replace manual `retain`/`release`
   memory management. Reference counts are tracked by Rust's RAII drop semantics, preventing
   leaks and dangling pointers across FFI boundaries.
3. **Zero Shared API Leakage**: The migration is strictly internal to `crates/native-gui-cocoa/src/lib.rs`.
   The `Ui<B>` manager, `WidgetSpec`, and public application surfaces remain 100% backend-agnostic.
4. **Rust 2024 Readiness**: Eliminates deprecated macro expansions and lint warnings, compiling
   with clean zero-warning builds under `cargo clippy --all-targets --features cocoa-backend -- -D warnings`.

### 8.2 Reviewing unsafe AppKit boundaries

Each `unsafe` block and `unsafe impl` in `crates/native-gui-cocoa/src/lib.rs` has an adjacent
`// SAFETY:` comment. The focused `scripts/check_safety_comments.py` checker enforces
that placement and self-tests its detection rules; it does not prove the argument
correct. Review each call against its actual invariants: main-thread affinity, object
and borrow lifetimes, selector ABI, pointer validity, and retain/autorelease ownership.
The checker registers every native backend (`cocoa`, `gtk`, `win32`) and, when
`--backend` is omitted, scans all of them in one pass, so this chapter's Cocoa files
share a single guard with GTK and Win32 and CI enforces all three; `--backend cocoa`
narrows the scan to this crate. It remains a placement check, not a soundness proof.

### 8.3 AppKit exceptions must never be raised across the boundary

AppKit reports programmer errors such as an out-of-range index by raising an
`NSException` (`NSRangeException`), not by returning nil or a BOOL. That exception
cannot unwind into Rust: the Objective-C and Rust personality routines disagree about
the exception namespace, so the runtime prints
`fatal runtime error: Rust cannot catch foreign exceptions, aborting` and kills the
process (`SIGABRT`) before any Rust `Result` can exist. A `#[test]` cannot contain it
either — the abort happens underneath `catch_unwind`, so it takes the whole test binary
with it.

The rule that follows is that a value-dependent AppKit call is guarded *before* the
send, so the exception is unreachable rather than caught:

```rust
// B-1017: only a real page index is selectable; anything else would raise.
let items: i64 = msg_send![view, numberOfTabViewItems];
if (index as i64) < items {
    let _: () = msg_send![view, selectTabViewItemAtIndex: index as i64];
}
```

Ignoring the impossible index (rather than erroring) is the deliberate cross-backend
contract: GTK's `set_current_page` and Win32's `TCM_SETCURSEL` ignore an index past the
last page, so all three native lanes behave identically and no lane aborts. Two live
Cocoa defects of this class — `setEditable:` sent to an `NSTableView`, which does not
implement it, and the unguarded `selectTabViewItemAtIndex:` —
came from exactly this mistake: an unsupported selector or an unchecked index is a
process abort, not a failed call.

A related trap for the unit-test lane: `addTabViewItem:` makes `NSTabView` build its
segmented control through `-[NSCell cellSize]`, which blocks on a main-thread
condition variable. libtest runs test bodies on worker threads, so a Cocoa unit test
must not create a tab view with pages; the headerless page-less creation and the
bounds-checked setter are exercised there, and selecting a real page is covered on the
hardware lane where the app owns the main thread.

The same rule applies to menus. `NSMenu` mutation can notify the main thread
synchronously; a worker calling `add_submenu` while the main thread waits for
libtest deadlocks. Run the persistent `dynamic_menu_smoke` example on the main
thread instead of ignoring a worker test and counting it as passed.

Native collections need mutation-safe indexing too. AppKit's `tableColumns`
array changes as you remove columns, so Cocoa removes them from the end. When
the grid's column count changes, a full row reload replaces the splice:
rebuilding columns can refresh the native row cache, and applying an insertion
afterward would count the same rows twice. `grid_column_refresh_smoke` pins
shrinking, growing, empty-cell rows and exact native row counts; the actual
SQLite Explorer Sample: Join action also passed.

Fixed-height grid rows must not wrap text into a hidden second line. Cocoa
sets each grid data cell to single-line mode with wrapping disabled and
`NSLineBreakMode::ByTruncatingTail`; overflowing values show a tail ellipsis
without changing the model's text. The same column-refresh smoke now
reads these native properties after every rebuild. Main-thread grid
formatting/editing contracts and the 52-test Cocoa bridge suite still pass;
the change is restricted to grid cells, not list/tree row rendering.

Icon-only toolbar tools use `ToolSpec::accessible_name` for the native
accessibility label, independently of their empty visible label. The
`toolbar_accessibility_smoke` example reads the live label on creation and after
`ToolUpdate`. This is Cocoa name/readback evidence; GTK and Win32 consumption
remain tracked by, and a full VoiceOver workflow is not claimed.

An explicit shared layout pass also owns geometry. Cocoa distinguishes
`Backend::set_layout_size`/`set_layout_position` from application-requested
sizes and positions: native flow must not overwrite computed frames, including
a child at `(0, 0)`, or reposition a shared-layout split divider. Imperative
trees without a shared layout pass keep native flow. `shared_layout_smoke`
compares every native frame with its shared frame across resize cycles.

The generic file-drop setter does not have a Cocoa bridge yet. Enabling it
returns `UnsupportedCapability("drag_file_drop")`; disabling an inert target
succeeds. A clean refusal is not the same as being able to drop files from Finder,
and it says nothing about the separate RichText drag paths.

---

## 9. Capability Gaps and Honesty Callouts

The library never fakes a capability or fails silently. When a platform or control cannot
honor a request, it returns a typed error:

<!-- sample: standalone crate=native-gui -->
```rust
pub enum GuiError {
    UnsupportedWidget(&'static str),
    UnsupportedCapability(String),
    // ...
}
```

Table 21.3 documents the exact capability boundary on macOS today:

| Feature / Operation | Behavior on macOS | Underlying Technical Reason |
|---|---|---|
| `WidgetKind::VulkanCanvas` | `Err(GuiError::UnsupportedCapability("vulkan_surface"))` | Cocoa advertises no Vulkan host surface; MoltenVK is not bundled and the Vulkan-to-Metal fallback bridge (M17) remains planned. Native Metal content is supported through `WidgetKind::MetalCanvas`. |
| `ToolbarOrientation::Vertical` | `Err(GuiError::UnsupportedCapability("toolbar_vertical"))` | `NSToolbar` is strictly window-pinned and horizontal in AppKit. |
| `DataGrid` Frozen Rows | Supported (`rows > 0, cols == 0`) | `NSTableView` floats leading rows as group rows so they stay visible during vertical scrolling. |
| `DataGrid` Frozen Columns | `Err(GuiError::UnsupportedCapability("set_data_grid_frozen_panes with frozen columns on macOS (NSTableView cannot freeze columns)"))` | `NSTableView` scrolls columns as a single coordinate plane and provides no column-freezing primitive. |
| `Canvas` IME Composition | Silent text commit | `CompositionChanged` preedit events await dedicated `NSTextInputClient` conformance (untracked future work); text input commits characters directly via `keyDown:`. |

---

## 10. Verifying Cocoa from Any Host

Most developers do not develop on macOS hardware, and the project's primary development
environment is Windows/Linux. To prevent the Cocoa backend from bitrotting, the `macos-verify`
workflow enables complete cross-target checking from any machine:

```bash
# Verify the Cocoa library crate compiles cleanly for Apple Silicon
cargo check --target aarch64-apple-darwin --lib --features cocoa-backend

# Verify all examples compile against the Cocoa backend
cargo check --target aarch64-apple-darwin --examples --features cocoa-backend

# Run Clippy checks with warnings treated as errors
cargo clippy --target aarch64-apple-darwin --lib --features cocoa-backend -- -D warnings
```

### Understanding the Evidence Tiers
- **`L0` Compile-Verified**: The code passes `cargo check --target aarch64-apple-darwin`. It
  guarantees type safety, correct signatures, and SDK symbol resolution.
- **`L1`/`L2` CI Headless**: Runs on GitHub Actions `macos-latest` runners (`MATRIX-007`). Runs
  headless tests, verifies class declarations, and exercises memory bridges.
- **`L3` Live Contract Verification**: Runs on live macOS hardware via `crates/native-gui/tests/cocoa_contracts.rs`,
  asserting live `NSView` geometry, refusal taxonomy, outline hierarchies, and native affordances.
- **`L4` Hardware & Screenshot Smoke**: Requires a physical Mac display or virtual window session
  (`scripts/capture_macos_screenshots.sh`). 73 of the 74 examples have verified
  window-scoped Retina PNGs after and; one Vulkan canvas example remains unsupported.

Never describe a cross-compiled patch as "tested on macOS." Always state the exact evidence level
in PR descriptions and backlog claims.

---

## Summary

You now know what Cocoa ships, what it refuses, and how AppKit events reach your handlers:

- The Cocoa backend (`crates/native-gui-cocoa/src/lib.rs`) implements real AppKit controls behind the
  optional `cocoa-backend` Cargo feature, powered by modern `objc2`.
- Cocoa maps core and collection controls to authentic AppKit views; support is
  capability-specific, and unsupported surfaces remain explicit in `MATRIX-007`.
- AppKit tells the backend about clicks and changes through eleven small Objective-C
  classes the backend registers itself (action, picker, completion, rich-text,
  toolbar, and table delegates; window, appearance, and display observers; canvas and
  image views). Each one saves the event in a thread-local queue instead of calling
  your code in the middle of AppKit's work.
- AppKit only holds *weak* references to targets and delegates, which means it will
  not keep them alive. `MacosBackend` keeps its own strong references in `NativeWidget`
  and `CollectionEntry` so the bridges do not vanish while still in use.
- Automatic container flow layout (`plan_flow`) provides Win32-parity vertical and horizontal
  stacking with 8 px spacing, GroupBox title insets, cross-axis fill, and anchored layout decoupling.
- Proportional split panes (`plan_split`) normalize `NSSplitView` to side-by-side default layout
  and distribute free space around native divider thickness.
- Empty collection views and text areas configure `NSBezelBorder` to maintain native boundaries
  against macOS's white window background; `Canvas` receives an `NSShadow` document page shadow.
- Canvas mouse input now reaches the shared pointer-event contract, allowing native paint tools
  to drive document updates and raster-surface redraws.
- Toolbar stock icons map to native SF Symbols, text-only tools receive titled push-button bezels,
  and compound `SpinBox` views pair an `NSTextField` with an `NSStepper`.
- The `macos-verify` workflow allows any contributor on Windows or Linux to cross-compile and
  validate the lane with standard Rust tooling.

---

## Try it

1. Run `cargo check --target aarch64-apple-darwin --lib --features cocoa-backend` on your host.
   Observe the clean compiler output and verify that all symbols resolve under modern `objc2`.
2. In `crates/native-gui-cocoa/src/lib.rs`, inspect `plan_flow` and `plan_split`. Trace how `FLOW_GAP` and
   `dividerThickness` maintain consistent spacing across container reflows and split resizing.
3. On a macOS host (or in CI under `MATRIX-007`), run `cargo test --features cocoa-backend --test cocoa_contracts`.
   Examine how `native_frame`, `native_link_styled`, and `native_has_boundary` probe live AppKit
   properties without breaking transactional safety.

---

*Sources:* narrative backlog refs: `B-1014`, `B-1015`, `B-1025`, `B-1030`, `B-1034`, `B-1035`, `B-1036`, `B-1052`, `B-1305`, `B-1318`, `B-1331`, `B-1332`, `B-575`, `B-653`, `B-654`, `B-655`, `B-657`; table/code backlog refs retained: `B-1017`, `B-1155`, `B-150`, `B-152`, `B-178`, `B-632`, `B-645`, `B-650`, `B-651`, `B-691`, `B-716`, `B-719`, `B-798`, `B-976`;
 `crates/native-gui-cocoa/src/lib.rs`, `apps/native-gui-examples/examples/gui_drawing_board.rs`,
`apps/native-gui-examples/examples/common/drawing_board_core.rs`, `scripts/check_safety_comments.py`, `docs/platforms/macos.md`,
`docs/reference/widget-reference.md`, `docs/decisions/cap-026-gpu-surface-contract.md`,
`crates/native-gui/tests/cocoa_contracts.rs`,
`docs/quality/testing-matrix.md`, `.github/skills/macos-verify/SKILL.md`, `docs/backlog.md`
(`MATRIX-007`, `B-150`, `B-152`, `B-178`, `B-179`, `B-190`, `B-440`, `B-463`, `B-632`,
`B-645`, `B-650`, `B-651`, `B-652`, `B-653`, `B-654`, `B-655`, `B-656`, `B-657`, `B-1135`).

**Next:** [Chapter 22 — Parity, Capabilities, and the Platform Matrix](ch-22-parity-and-capabilities.md) →
