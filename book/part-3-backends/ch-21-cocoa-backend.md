# Chapter 21 — Cocoa: The Road to macOS

The macOS lane is the newest and the least finished backend in the repository, and this
chapter treats that as the engineering fact it is. What exists: a working `MacosBackend`
behind the `cocoa-backend` Cargo feature whose core mapping runs on real Mac hardware —
every native example (`gui_*`) launches there (B-440) — backed by a rigorous requirements
document, an AppKit architecture, a headless bridge test suite in CI (`MATRIX-007`), and a
verification workflow (`macos-verify`) that lets contributors on Windows and Linux
cross-compile the lane without owning an Apple device. What does not exist yet: full widget
parity across every advanced control, the `objc2` migration, and complete visual screenshot
coverage across all configurations.

Read this chapter as an architectural deep dive and an engineering runbook. We examine how a
Rust GUI library communicates with the Objective-C runtime, how AppKit's inverted Cartesian
coordinate space is tamed, how delegates and action targets bridge into `UiEvent`s without
re-entrancy deadlocks, and where the exact boundaries of support lie.

**In this chapter:**

- Where the lane stands: current matrix status, gates, and evidence tiers.
- The complete 27-variant `WidgetKind` AppKit mapping table.
- Event-bridge architecture: `NRGActionTarget`, delegates, notification observers, and the event pump.
- A worked event trace: from physical hardware mouse-down to `UiEvent::Clicked`.
- Memory management and lifetime discipline in an Objective-C runtime world.
- Coordinate space reconciliation: top-left logical coordinates versus AppKit bottom-left Cartesian space.
- The `cocoa`/`objc` → `objc2` migration roadmap.
- Capability gaps and honesty callouts: what refuses, what degrades, and why.
- Cross-host verification from Windows and Linux (`macos-verify`).
- Contributor runbook: how to implement, test, and evidence a Cocoa widget.

---

## 1. Status and Evidence Discipline

The repository's convention for the macOS lane is uncompromising: **no claims the matrix does
not show.**

```mermaid
flowchart TD
    subgraph Shared["Backend Agnostic Model (src/)"]
        UI["Ui<MacosBackend>"]
        SPEC["WidgetSpec & WidgetKind"]
        EVQ["UiEvent Queue"]
    end

    subgraph CocoaLane["Cocoa Backend (src/backend/macos_cocoa.rs)"]
        MB["MacosBackend"]
        PUMP["pump_native_events()"]
        BRIDGED["Thread-Local BRIDGED_EVENTS"]
        BRIDGES["ObjC Bridges:
        - NRGActionTarget
        - NRGWindowDelegate
        - NRGTableBridge
        - NRGAppearanceObserver"]
    end

    subgraph AppKit["macOS AppKit & OS Substrate"]
        NSAPP["NSApplication (NSApp)"]
        RUNLOOP["NSRunLoop (kCFRunLoopDefaultMode)"]
        VIEWS["Native NSViews / NSWindows:
        - NSWindow, NSButton, NSTextField
        - NSSlider, NSStepper, NSProgressIndicator
        - NSScrollView + NSTableView / NSOutlineView
        - NRGCanvasView (drawRect:)"]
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
| Backend module | `src/backend/macos_cocoa.rs`, gated by `cfg(target_os = "macos")` + `features = ["cocoa-backend"]` | `B-178` |
| Dependencies | `cocoa = "0.26"`, `objc = "0.2"` (transitioning to `objc2`) | `B-150` |
| Widget coverage | 24 of 27 `WidgetKind` variants instantiate real native views; 3 variants return structured `UnsupportedWidget` | `B-179`, `B-190` |
| Evidence level | `MATRIX-007` runs compile checks plus headless unit/bridge suites in CI (`cocoa-macos` on `macos-latest`); hardware smoke in progress | `MATRIX-007`, `B-463` |
| Parity gate | **Excluded** from the strict PR gate (`Mock + GTK4 + Win32`). Cocoa is an active development lane | `CONTRIBUTING.md` |
| Documentation | `docs/platforms/macos.md` (normative spec, AppKit mappings, test plan, bounty ledger) | `B-152` |

When documentation or release notes state that a control is supported on macOS, it means the
code compiles cleanly against the Apple SDK and exercises verified unit bridges — not that every
edge case of macOS rendering has reached visual screenshot sign-off.

**B-638 layout update.** Cocoa now wraps scroll-enabled containers in `NSScrollView`
and sizes the document view from child frames. `ImageFit::Cover` draws a centered,
aspect-preserving crop in `NRGImageView`. The Cocoa compile, unit, and lint lanes pass;
the capture lane owns visual confirmation, so these changes do not claim screenshot
sign-off.

**B-650 automatic flow layout.** AppKit has no box layout, so before B-650 every child
of a `Container` landed at the same default origin unless the app ran `compute_layout`.
The backend now flows children like the Win32 lane does: vertical or horizontal stacking
with an 8 px default gap, `set_container_gap`/`set_container_padding`, a title inset for
`GroupBox`, cross-axis fill for containers and collections, a lone container growing to
fill its parent, and a reflow when a window resizes. A child given an explicit
`set_position` is anchored and left alone, so `compute_layout` apps keep their geometry.
`tests/cocoa_contracts.rs` checks live `NSView` frames through the hidden
`native_frame`/`native_subview_count`/`native_row_count` hooks, and the spin-box, tree-view,
and background-colors captures were retaken on 2026-10-02.

**B-651 link and toolbar affordances.** A `LinkLabel` is a borderless `NSButton`, which by
default draws a plain gray title. The backend now sets an attributed title with
`[NSColor linkColor]`, a single underline, and leading alignment, and reapplies it on
every `set_text`. A `ToolDisplay::TextOnly` toolbar tool has no image, and a bordered
`NSToolbarItem` with no image draws an empty bezel; the backend now gives such items a
`title` (macOS 10.15+), which AppKit renders as a text push button, and switches an
all-text toolbar to `NSToolbarDisplayModeIconOnly` so the label does not repeat as a
caption. The hidden `native_link_styled`/`native_toolbar_items` hooks back the live
assertions in `tests/cocoa_contracts.rs`.

**B-652 separators in the flow.** A `Separator` is an `NSBox` of type `NSBoxSeparator`,
which draws a horizontal or vertical rule according to its frame's aspect. The flow
now treats it like a collection on the cross axis: it stretches across the container
and keeps its 1 pt thickness on the main axis, and in a horizontal container its
default size is swapped so it becomes a full-height vertical rule.

**B-653 split panes and layout roots.** `NSSplitView` defaults to stacking its
panes (`isVertical == NO`), the opposite of GTK `Paned` and the Win32 split, so
creation now sets `setVertical:` unless the spec asks for `Vertical`. The backend
owns pane frames the way `Paned` does: the first pane gets the ratio share of the
extent minus the divider thickness and the second takes the rest, whatever
geometry a layout-root pass pushed onto the panes. Like Win32, a `(0, 0)` position
is not an anchor, because `Ui::compute_layout` emits it for every node it leaves
to the native container. Two layout-root limits remain open and are shared with
Win32 rather than specific to Cocoa: a hidden widget still takes up space in the
taffy pass, and a tab strip whose pages are empty collapses to zero height. The
WYSIWYG designer's tab strip shows both.

**B-654 empty surfaces on a white window.** Current macOS draws
`windowBackgroundColor` as white, and `NSScrollView` defaults to `NSNoBorder`,
so an empty list or text area was just white space and a blank canvas had no
visible edge. Collection views and `TextArea` now use the `NSBezelBorder` frame
that Interface Builder gives tables and text views. The canvas gets a soft
`NSShadow` page shadow, Preview's document idiom, which marks its bounds without
covering any of its pixels. The Win32 capture of the paint app shows the same
white-on-white canvas; only GTK's grey window background separates it there.

**B-655 capture hygiene.** A blank `gui_spin_control` capture came from the
capture script, not the backend. AppKit keeps an off-screen 500x500 helper
window in the process, and window discovery picked the largest window owned by
the PID, so it captured that invisible surface. Discovery now considers only
on-screen windows. The same row found the toolbar capture was older than the
B-651 stock-image work; the retaken capture shows SF Symbol glyphs, and the
live contract test now checks each stock role for a native image.

---

## 2. Complete AppKit Control Mapping

`MacosBackend::create_widget` inspects the incoming `WidgetSpec` and constructs the matching
native AppKit view hierarchy in `create_native_view`. Table 21.2 specifies the complete
exhaustive mapping across all 27 `WidgetKind` variants:

| `WidgetKind` | Native AppKit Control | Key Configuration & Selectors | Operational Notes |
|---|---|---|---|
| `Window` | `NSWindow` | `initWithContentRect:styleMask:backing:defer:` (`Titled`, `Closable`, `Miniaturizable`, `Resizable`) | Sets `setReleasedWhenClosed:NO`; wires `NRGWindowDelegate` for close and resize notifications. |
| `Container` | `NSView`; wrapped by `NSScrollView` when scrolling is enabled | `setDocumentView:`, axis-specific scroller policies | Keeps the container as the document view; its extent follows child frames while the shared top-left frame model is retained. |
| `Button` | `NSButton` | `setBezelStyle:NSRoundedBezelStyle` | Wires `NRGActionTarget` with `nrgHandleAction:` to emit `UiEvent::Clicked`. |
| `Checkbox` | `NSButton` | `setButtonType:NSButtonTypeSwitch` (3) | Translates boolean state to `NSControlStateValueOn` (1) / `Off` (0). |
| `RadioButton` | `NSButton` | `setButtonType:NSButtonTypeRadio` (4) | Uses AppKit radio button cell styling; mutual exclusion managed via application logic. |
| `Label` | `NSTextField` | `setEditable:NO`, `setDrawsBackground:NO`, `setBezeled:NO`, `setSelectable:NO` | Standard read-only static text display; supports theme font and foreground colors. |
| `TextInput` | `NSTextField` | `setEditable:YES`, `setBezeled:YES` | Single-line editable field; supports auto-completion via `NRGCompletionDelegate` (INPUT-001c). |
| `TextArea` | `NSScrollView` + `NSTextView` | `setDocumentView:`, `setHasVerticalScroller:YES` | Multi-line text editor inside scrollable viewport; UTF-16 selection clamping (FS-312). |
| `Slider` | `NSSlider` | `setMinValue:`, `setMaxValue:`, `setDoubleValue:`, `setAltIncrementValue:` | Horizontal continuous or discrete trackbar control. |
| `SpinBox` | `NSView` wrapper holding an `NSTextField` and an `NSStepper` | `setMinValue:`, `setMaxValue:`, `setIncrement:`, `setDoubleValue:`, `takeIntegerValueFrom:` | Value field plus stepper arrows (B-650); the two stay in sync both ways. |
| `ProgressBar` | `NSProgressIndicator` | `setIndeterminate:NO`, `setMinValue:0.0`, `setMaxValue:100.0` | Determinate progress bar; animated via `setDoubleValue:`. |
| `ComboBox` | `NSComboBox` | `setNumberOfVisibleItems:10`, `addItemWithObjectValue:` | Dropdown combo selector; populates items from `data_list_items`. |
| `Tabs` | `NSTabView` | `addTabViewItem:`, `selectTabViewItemAtIndex:` | Tabbed notebook; child containers added via `attach_view` become page views. |
| `Image` | `NRGImageView` (`NSImageView`) | `setImageScaling:`, custom `drawRect:` for `Cover`, `addGestureRecognizer:` | Custom subclass with click/double-click gesture recognizers; `Cover` uses a centered source crop. |
| `DatePicker` | `NSDatePicker` | `setDateValue:`, `NSDateFormatter ("yyyy-MM-dd")` | Calendar/text date input formatted according to ISO 8601 strings. |
| `LinkLabel` | `NSButton` | `setBordered:NO`, `setAttributedTitle:` | Unbordered button with link color and underline (B-651); clicks resolve URL from registry and emit `UiEvent::LinkActivated`. |
| `Separator` | `NSBox` | `setBoxType:NSBoxSeparator` (2) | Standard horizontal dividing rule. |
| `GroupBox` | `NSBox` | `setTitle:`, `setBoxType:NSBoxPrimary` | Titled frame border grouping related controls. |
| `SplitPane` | `NSSplitView` | `initWithFrame:`, `setDividerStyle:` | Movable splitter container; lays out two resizable child panes. |
| `FileChooserDialog` | `NSButton` → `NSOpenPanel` | `runModal`, `setCanChooseFiles:`, `setCanChooseDirectories:` | Button triggers modal `NSOpenPanel` / `NSSavePanel`; emits `SelectionChanged`. |
| `AlertDialog` | `NSButton` → `NSAlert` | `setAlertStyle:`, `addButtonWithTitle:`, `runModal` | Button triggers modal alert dialog; styled according to `AlertLevel`. |
| `Toolbar` | `NSView` + `NSToolbar` | `[window setToolbar:]`, `NSToolbarDelegate` | Window-owned toolbar; view serves as layout anchor, and tool icons use the shared Cocoa stock-art resolver (SF Symbols with named-image fallbacks); text-only tools get a titled bezel (B-651). |
| `Canvas` | `NRGCanvasView` (`NSView`) | `isFlipped:YES`, `drawRect:`, `acceptsFirstResponder:YES` | Custom retained-mode drawing view; renders `CanvasScene` and `CanvasSurface`. |
| `ListView` | `NSScrollView` + `NSTableView` | Driven by `NRGTableBridge` (`NSTableViewDataSource`) | Single-column list with selection and drag/drop support. |
| `DataList` | `NSScrollView` + `NSTableView` | Driven by `NRGTableBridge` (`NSTableViewDataSource`) | Multi-column list with `ColumnSpec` headers and arbitrary rows. |
| `DataGrid` | `NSScrollView` + `NSTableView` | `setGridStyleMask:NS_TABLE_GRID_LINES`, `setHasHorizontalScroller:YES` | Tabular data grid with string matrix or virtual `DataGridModel`. |
| `TreeView` | `NSScrollView` + `NSOutlineView` | Driven by `NRGTableBridge` (`NSOutlineViewDataSource`) | Hierarchical outline view with expandable tree nodes and node identities; indented `text` builds the tree when no `tree_items` are given, and the outline starts fully expanded (B-650). |
| `VulkanCanvas` | *None* | *Returns typed error* | Returns `Err(GuiError::UnsupportedWidget("vulkan_canvas"))`. macOS lacks native Vulkan. |
| `ColorDialog` | *None* | *Returns typed error* | Returns `Err(GuiError::UnsupportedWidget("color_dialog"))`. Tracked under NPC-004 (`NSColorPanel`). |
| `FontDialog` | *None* | *Returns typed error* | Returns `Err(GuiError::UnsupportedWidget("font_dialog"))`. Tracked under NPC-006 (`NSFontPanel`). |

Every single `WidgetKind` variant is accounted for. There are no silent omissions or default
fallbacks that produce unmapped dummy pointers.

---

## 3. Event-Bridge Architecture

AppKit's communication model relies heavily on Objective-C target/action selectors and delegate
protocols. Because Rust closures and traits cannot be directly passed as Objective-C function
pointers without formal FFI dispatchers, `MacosBackend` registers four runtime Objective-C
classes via `objc::declare::ClassDecl`.

### 3.1 The Registered Bridge Classes

1. **`NRGActionTarget`**:
   Inherits from `NSObject`. Implements action selectors invoked by control clicks:
   - `nrgHandleAction:(id)sender`: Decodes `nrgKind` ivar. For standard buttons, emits
     `UiEvent::Clicked`. For menu items, emits `UiEvent::MenuItemSelected`. For link labels,
     looks up registered target URLs and emits `UiEvent::LinkActivated`. For file dialogs,
     launches `NSOpenPanel` and emits `UiEvent::SelectionChanged`.
   - `nrgHandleImageActivated:(id)sender`: Invoked by a double-click gesture recognizer on an
     `NRGImageView`, emitting `UiEvent::Activated { widget_id, index: None }`.
   - `validateToolbarItem:(id)item -> BOOL`: Evaluates dynamic toolbar item enablement based on
     the internal `ToolbarWiring` registry.

2. **`NRGWindowDelegate`**:
   Inherits from `NSObject`. Conforms to `NSWindowDelegate`:
   - `windowWillClose:(id)notification`: Reads `nrgWidgetId` ivar and posts `UiEvent::WindowClosed`.
   - `windowDidResize:(id)notification`: Reads the new window content frame bounds and posts
     `UiEvent::WindowResized { widget_id, width, height }`.

3. **`NRGTableBridge`**:
   The workhorse for collection widgets (`ListView`, `DataList`, `DataGrid`, `TreeView`).
   Implements both `NSTableViewDataSource` / `NSTableViewDelegate` and
   `NSOutlineViewDataSource` / `NSOutlineViewDelegate`:
   - `numberOfRowsInTableView:` / `tableView:objectValueForTableColumn:row:`: Serves flat and grid data.
   - `tableViewSelectionDidChange:`: Translates selection changes into `UiEvent::SelectionChanged`
     or `UiEvent::MultiSelectionChanged`.
   - `tableView:heightOfRow:`: Applies custom per-row height overrides (`set_data_grid_row_height`).
   - `outlineView:numberOfChildrenOfItem:` / `outlineView:child:ofItem:` / `outlineView:isItemExpandable:`:
     Walks flattened hierarchical tree forests.
   - `tableView:pasteboardWriterForRow:` / `acceptDrop:`: Implements inter-row drag and drop via
     custom `rs.native-gui-rs.table-row` pasteboard items.

4. **`NRGAppearanceObserver`**:
   Observes distributed system notifications (`AppleInterfaceThemeChangedNotification`). Reads
   `[NSApp effectiveAppearance]` and posts `UiEvent::ThemeChanged { mode }` when the user
   switches macOS system appearance between Light and Dark mode (CAP-004c).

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
    [target nrgHandleAction:button]
       │
       ▼
 5. Objective-C runtime enters extern "C" fn handle_action(this, _cmd, sender)
    - Reads ivar "nrgKind" == ACTION_KIND_CLICKED
    - Reads ivar "nrgFirstId" == 42 (the WidgetId)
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
    - Registered ui.on_click(btn_id, ...) closures run first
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
pointers. If the Rust backend creates an `NRGActionTarget` or `NRGTableBridge` and immediately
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
1. `make_action_target` allocates an `NRGActionTarget` with retain count +1.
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
retained `NSNumber`s is generated. When the widget is destroyed, `entry.release_identities()`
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

For the retained vector `Canvas` (`NRGCanvasView`), computing Y-inversion for every primitive
path, line, and bezier arc would introduce substantial runtime overhead and complicate text
rendering. Instead, `NRGCanvasView` overrides AppKit's `isFlipped` selector:

```rust
extern "C" fn canvas_is_flipped(_this: &Object, _cmd: Sel) -> BOOL {
    YES
}
```

Returning `YES` causes AppKit to invert the graphics context coordinate space for that view,
aligning `(0, 0)` at the top-left and allowing canvas display lists to replay verbatim without
coordinate modification.

---

## 7. The `objc2` Migration Roadmap

Today, `MacosBackend` links against the older `cocoa` (v0.26) and `objc` (v0.2) crates. While
functional, these crates carry known architectural debt:
- They use unchecked untyped `msg_send!` macros, where selector spelling errors or argument
  type mismatches manifest as runtime traps rather than compile errors.
- The `cocoa` crate has been declared unmaintained upstream in favor of `objc2`.
- Rust 2024 / newer compiler editions flag warnings on macro expansions.

The project maintains a deliberate migration plan (`B-150` / `B-152` family) to transition to
`objc2` and `objc2-app-kit`.

### The Migration Design Tenets
1. **Zero leakage into the shared API**: The migration is strictly internal to
   `src/backend/macos_cocoa.rs`. Neither `Ui<B>`, `WidgetSpec`, nor application code will change.
2. **Type-safe selectors**: `objc2` provides strongly-typed method wrappers around AppKit
   classes, eliminating raw string selectors like `sel!(setBezelStyle:)`.
3. **Automatic ARC management**: `objc2::rc::Id` and `Retained` types replace manual
   `msg_send![obj, retain]` and `release_object` helpers, preventing lifetime leaks at compile time.

---

## 8. Capability Gaps and Honesty Callouts

The library never fakes a capability or fails silently. When a platform or control cannot
honor a request, it returns a typed error:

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
| `WidgetKind::VulkanCanvas` | `Err(GuiError::UnsupportedWidget("vulkan_canvas"))` | macOS has no native Vulkan driver; Metal is the platform standard. (MoltenVK is not bundled). |
| `WidgetKind::ColorDialog` | `Err(GuiError::UnsupportedWidget("color_dialog"))` | `NSColorPanel` modal sheet mapping is in design under NPC-004. |
| `WidgetKind::FontDialog` | `Err(GuiError::UnsupportedWidget("font_dialog"))` | `NSFontPanel` modal sheet mapping is in design under NPC-006. |
| `ToolbarOrientation::Vertical` | `Err(GuiError::UnsupportedCapability("toolbar_vertical"))` | `NSToolbar` is strictly window-pinned and horizontal in AppKit. |
| `DataGrid` Frozen Panes | `Err(GuiError::UnsupportedCapability("data_grid_frozen_panes"))` | `NSTableView` has no native frozen columns or split-pane pinning mechanism. |
| `Canvas` IME Composition | Silent text commit | `CompositionChanged` preedit events await full `NSTextInputClient` conformance (B-155). |

---

## 9. Verifying Cocoa from Any Host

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
- **`L3`/`L4` Hardware & Screenshot Smoke**: Requires a physical Mac display or virtual framebuffer
  session (`capture_macos_screenshots.sh`).

Never describe a cross-compiled patch as "tested on macOS." Always state the exact evidence level
in PR descriptions and backlog claims.

---

## Summary

- The Cocoa backend (`src/backend/macos_cocoa.rs`) implements real AppKit controls behind the
  optional `cocoa-backend` Cargo feature.
- 24 of 27 `WidgetKind` variants map to authentic AppKit views (`NSButton`, `NSTextField`,
  `NSSlider`, `NSTabView`, `NSTableView`, `NSOutlineView`, etc.).
- Event handling uses four registered Objective-C classes (`NRGActionTarget`, `NRGWindowDelegate`,
  `NRGTableBridge`, `NRGAppearanceObserver`) that stage callbacks into a thread-local queue to
  prevent re-entrancy deadlocks.
- All target and delegate references in AppKit are weak; `MacosBackend` explicitly manages and
  retains bridge objects in `NativeWidget` and `CollectionEntry`.
- Coordinate inversion is solved via parent-relative dynamic Y-flipping in `apply_frame` and
  `isFlipped:YES` on custom canvas views.
- Unsupported controls (`VulkanCanvas`, `ColorDialog`, `FontDialog`, vertical toolbars) fail
  honestly with structured, typed `GuiError` variants.
- The `macos-verify` workflow allows any contributor on Windows or Linux to cross-compile and
  validate the lane with standard Rust tooling.

---

## Try it

1. Run `cargo check --target aarch64-apple-darwin --lib --features cocoa-backend` on your host.
   Observe the compiler output and note which warnings originate from deprecated `cocoa` crate
   bindings versus local code.
2. In `src/backend/macos_cocoa.rs`, examine `create_collection_view`. Follow the construction of
   `NSScrollView` and `NSTableView` and identify how horizontal scrollbars are conditionally
   enabled for `WidgetKind::DataGrid`.
3. Locate `apply_frame` in `src/backend/macos_cocoa.rs`. Write a mathematical formula for the
   converted Y origin of a child widget given container height $H$, child Y offset $y$, and
   child height $h$. Verify that when $y = 0$, the child sits at the visual top of the parent.

*Sources:* `src/backend/macos_cocoa.rs`, `docs/platforms/macos.md`,
`.github/skills/macos-verify/SKILL.md`, `docs/backlog.md` (`MATRIX-007`, `B-150`, `B-152`,
`B-178`, `B-179`, `B-190`, `B-440`, `B-463`).

**Next:** [Chapter 22 — Parity, Capabilities, and the Platform Matrix](ch-22-parity-and-capabilities.md) →
