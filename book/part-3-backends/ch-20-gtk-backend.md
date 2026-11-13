# Chapter 20 — GTK4: Real Controls on Linux

![Chapter 20 Illustration](../media/ch20-1792464131127-6ad15c55.jpg)

> **The Truth Underfoot**  
> *In a rain-washed garret listening to the storm beat against church steeples outside, a woman in a cloche hat levers up a weathered attic floorboard. Beneath the dust lies a concealed treasure trove: a rusted metal strongbox, tied bundles of correspondence, an antique doll, and keys. The inscription at the foot of the page observes: "...the truth had been underfoot all along."*
>
> **The Engineering Reality**  
> On Linux, GTK4 is what lies under the floorboards: the toolkit that actually builds the buttons and windows. This chapter lifts the boards. You will see how GTK's objects (GObjects) form a tree, how their signals become Native GUI events, how one main loop drives everything, and why styling here means CSS instead of Windows-style brushes. (The backend uses plain GTK4 and the system theme; it does not add GNOME's Libadwaita library.)

If you just read the Win32 chapter, GTK4 will feel like a relief. GTK already
thinks in roughly the same shapes the shared model does: a tree of widgets, each
widget firing named signals when something happens, and styling done with CSS, the
same style language web pages use. Most of the shared widget kinds have an obvious
GTK twin.

The differences that remain are the ones that bite: when a signal handler is
allowed to run, how containers lay out their children, and how the main loop is
driven and woken. This chapter walks through each so your first GTK debugging
session is a short one.

**In this chapter:**

- GTK's object model in three sentences.
- What each shared widget kind becomes in GTK.
- Why every GTK signal is turned into a queued event instead of calling your code.
- Styling with CSS instead of brushes.
- How the event loop starts, waits, and wakes up.
- Focus, clipboard, dialogs, and the GTK-specific surprises.
- A checklist for when something looks wrong.

## The object model, briefly

If you know Rust's `Rc`, you are most of the way to GTK. Three facts cover it:

1. Every widget is a **`GObject`**, GTK's base object type. It is
   *reference-counted*: it stays alive while something holds a reference, like an
   `Rc`. All widgets live in one tree on one thread.
2. Every interaction is a **signal**, a named notification such as
   `connect_clicked`, `connect_changed`, or `connect_activate`. When you connect a
   closure to a signal, GTK runs it right away, in the middle of whatever it was
   doing.
3. The whole UI lives inside GTK's **main context**, the event loop that waits
   for input and hands it out. There is no per-window procedure and no message
   queue of your own; the context *is* the loop.

Everything below follows from those three facts.

```mermaid
flowchart TD
    subgraph GTK_TREE["GTK4 GObject Hierarchy (Main Context)"]
        WIN["gtk::ApplicationWindow"]
        BOX["gtk::Box (Flow Container)"]
        BTN["gtk::Button"]
        ENTRY["gtk::Entry"]
        
        WIN --> BOX
        BOX --> BTN
        BOX --> ENTRY
    end

    subgraph SIGNALS["GObject Signals and Controllers"]
        S_CLK["connect_clicked"]
        S_CHG["connect_changed"]
        S_ACT["connect_activate"]
        
        BTN --> S_CLK
        ENTRY --> S_CHG
        ENTRY --> S_ACT
    end

    subgraph ADAPTER["GtkBackend Event Adapter"]
        QUEUE["Rc<RefCell<VecDeque<UiEvent>>>"]
        S_CLK -->|push Clicked| QUEUE
        S_CHG -->|push TextChanged| QUEUE
        S_ACT -->|push TextSubmitted| QUEUE
    end

    subgraph CORE["Native GUI Core"]
        DRAIN["Ui::dispatch_events()"]
        QUEUE --> DRAIN
    end
```
*Figure 20.1: GTK4 Signal Mediation Architecture: connecting GObject signals and event controllers into the single-threaded `UiEvent` FIFO queue.*

## The widget mapping

The backend's `create_widget` is a match over `WidgetKind`. The verified mappings
(kept in the `add-widget` skill and tested by the example suite):

| `WidgetKind` | GTK4 widget | Event wiring |
|---|---|---|
| `Window` | `gtk::ApplicationWindow` | unguarded `close-request` → `WindowClosed`; guarded request → `CloseRequested` and stop; frame-clock allocation changes → `WindowResized` |
| `Container` | `gtk::Box` in a `gtk::ScrolledWindow` | — (scroll flags applied to the scrolled window) |
| `GroupBox` | `gtk::Frame` wrapping a `gtk::Box` | — |
| `SplitPane` | `gtk::Paned` | — |
| `Label` | `gtk::Label` | — |
| `Button` | `gtk::Button` | `clicked` → `Clicked` |
| `RadioButton` | `gtk::CheckButton` (radio styling) | `toggled` → `Toggled` |
| `Checkbox` | `gtk::CheckButton` | `toggled` → `Toggled` |
| `Slider` | `gtk::Scale` | `value-changed` → `ValueChanged` |
| `SpinBox` | `gtk::SpinButton` | `value-changed` → `ValueChanged` |
| `Separator` | `gtk::Separator` | — |
| `Tabs` | `gtk::Notebook` | `switch-page` → `SelectionChanged` |
| `Image` | `gtk::Picture` | — |
| `DatePicker` | `gtk::MenuButton` with a `gtk::Popover` / `gtk::Calendar` | `day-selected` → `DateChanged` |
| `Calendar` | `gtk::Calendar` | `day-selected` → `CalendarDateSelected` (one selected date) |
| `LinkLabel` | `gtk::LinkButton` | `clicked`/activation → `LinkActivated` |
| `ListView` | `gtk::ListBox` | `row-selected` → `SelectionChanged` |
| `TreeView` | `gtk::ListBox` with indented rows | `row-selected` → `SelectionChanged` |
| `DataList` | `gtk::ListBox` | `row-selected` → `SelectionChanged` |
| `DataGrid` | custom-painted `gtk::DrawingArea` grid backed by `DataGridModel` | gesture-based cell events (see below) |
| `TextInput` | `gtk::Entry` | `changed` → `TextChanged`; `activate` → `TextSubmitted` |
| `TextArea` | `gtk::TextView` in a scrolled window | buffer changes → `TextChanged` |
| `RichText` | `gtk::TextView` in a scrolled window | buffer changes → `TextChanged`; `set_rich_text_runs` applies styled `GtkTextBuffer` tags |
| `ComboBox` | `gtk::DropDown` over a `StringList` | `selected` notify → `SelectionChanged` (with index) |
| `ProgressBar` | `gtk::ProgressBar` | — |
| `Canvas` | `gtk::DrawingArea` | drawing func replays the scene; controllers emit pointer/key events |
| `VulkanCanvas` | `gtk::DrawingArea` + native window handle | CAP-026 reports `vulkan_surface`; handles are surfaced for Wayland/X11 surface creation; `draw_demo_cube` paints a cairo fallback cube on the area's draw func and hides the host child window while it owns the canvas |
| `MetalCanvas` | *None* (unsupported on Linux) | Returns `Err(GuiError::UnsupportedCapability("metal_surface"))`; Apple-only hardware surface |
| `FileChooserDialog` | `gtk::Button` opening `gtk::FileDialog` (`open`/`select_folder`) | selection → `SelectionChanged` |
| `AlertDialog` | `gtk::Button` opening `gtk::AlertDialog` | severity title becomes the dialog heading, the message its body |
| `Toolbar` | `gtk::Box` of `ToggleButton`s + cross-axis `Separator`s, tool icons from the portable art provider (`gtk::Image` over the resolved raster, B-483) | clicks → `ToolActivated`/`ToolToggled` (radio exclusivity via the shared model), hover → `ToolHovered`, right-click → `ToolContext` (B-391); `ToolDisplay` picks icon, label, or both; an orientation switch re-lays the box (B-435) |

### Label presentation

`LabelAlignment` maps to `GtkLabel`'s horizontal alignment. `LabelWrap` maps
directly to Pango's word, character, and word-character modes; `None` leaves
automatic wrapping disabled and retains end ellipsizing for constrained
labels. The backend records the selected mode when creating the label and
reapplies it after `set_size`, so a later geometry update cannot replace a
caller-selected mode with a backend default.

### Window allocation and flow layout

GTK's `GtkWindow` allocation is sampled from its frame clock. The backend emits
`WindowResized` when the mapped allocation first becomes available and when it
later changes; `notify::width` and `notify::height` are not reliable allocation
notifications. Registering the window with `Ui::set_layout_root` therefore
replaces the construction-time size seed with the actual client dimensions.
When `Ui::set_close_guard` is active, the same `close-request` signal instead
queues `CloseRequested` and stops GTK's default close action; without the guard,
the native close proceeds and reports `WindowClosed`.

The layout engine's output is distinct from an app's explicit size/position requests.
The GTK backend applies computed expansion flags to native widgets, and leaves
child ordering/placement to GTK flow containers rather than translating each
computed offset into another margin. Explicit `set_size` and `set_position`
calls are intended to preserve manual geometry, and the focused Notepad
regression checks the mapped root and editor allocations under Xvfb. The later
B-734 regression covered seven examples whose top-level frames grew
to the Xvfb display height despite smaller requested sizes:
`gui_calculator`, `gui_access`, `gui_taborder`, `gui_keyboard`,
`gui_controls_lab`, `gui_todo_board`, and `gui_file_manager` (B-734).
The backend now separates computed expansion from minimum-size requests,
uses a lazy `GtkFixed` overlay for explicitly positioned children, and wraps
explicitly sized data lists in scroll containers. Canonical recaptures confirm
the requested sizes, including the 318x322 calculator and 960x600 File Manager.
These checks cover the named compositions, not every GTK allocation rule.

The full isolated GTK test matrix subsequently exposed two flow-root
regressions (B-740). Unpositioned window-root containers now live in the native
flow host; the fixed layer is installed only when manual children need it.
This lets Notepad's editor absorb its window allocation without treating
computed sizes as permanent minimums. Explicitly positioning a root moves it
to the fixed layer. Keyed row restoration waits until a rendered frame,
because an idle callback can still see the adjustment range before relayout.

The designer capture exposed another minimum-size feedback loop (B-744).
Computed containers use bounded viewports without adding scrollbars, and
computed DataList dimensions activate the same scrolling wrapper as explicit
sizes. Tabs retain their page, label and selection; split panes retain their
slot. Manual unsized widgets keep natural sizing. Frame sampling also excludes
the menu bar's real allocation when the fixed layer is absent, so flow roots
receive the content dimensions rather than menu-inclusive window dimensions.
Exact mapped-window tests and a fresh 960-by-600 designer capture verify this
allocation fix. The adaptive designer shell reserves inspector/actions/status
outside its scrollable canvas, with native notebook/toolbar preferred-size
measurement through `Backend::natural_size` (B-746). GTK4 adoption captures
verify the complete footer at 960x600; this does not establish Win32/Cocoa
runtime parity.

The next fresh-gallery pass found a narrower allocation boundary: authored
button width requests could exceed computed keypad widths, clipping Clear
even when the window had the requested size (B-749). Computed GTK widths now
cap oversized requests and reduce button padding only when native minima
exceed the available width. Unsized sliders reserve a usable track, and
manual split panes fill their parent so both child labels appear (B-750).
The same gallery pass caught the progress bar's flip side: a bare
`GtkProgressBar` measures a 4 px natural height, so an unsized bar was laid out
as a degenerate strip pinned to the window's top edge while Win32 created its
240x24 default. Creation now floors an unsized progress bar at that same
240x24 request (an explicit or computed size still replaces it), and the
contract test asserts the floor. GTK's own band is still drawn by the theme:
Adwaita paints a 4 px trough inside the 24 px control, so the platforms agree
on the control footprint, not on the painted stripe height (B-969).
Native geometry tests and serial re-captures cover those named regressions.

A few mappings deserve a note because they reveal design decisions:

- **`ListView` activates on double-click or Enter**, not on single click:
  `ListBox` defaults to single-click activation, which made one click emit both
  `SelectionChanged` and `Activated`. The backend turns that off to match Win32's
  `NM_DBLCLK`, so a launcher such as `gui_example_browser` selects on click and
  acts on double-click on both lanes.
- **`TreeView` and `ListView` are both `ListBox`-based** in the current first cut.
  Trees render as selectable indented rows (Chapter 13's note); migrating to
  `gtk::TreeView`/`TreeStore` or an expander-based list is tracked in the roadmap
  (`FS-006`). The shared model does not pretend the first cut is a full tree widget
  — but the *contract* (selection by index, `set_tree_items` content) holds today.
  B-735 corrected Dark-mode row contrast: GTK4 uses the `list` CSS node for
  these controls, not the obsolete `listbox` selector. Theme tokens now reach
  the list surface and text; the recaptured File Manager shows readable light
  text on a dark background.
  Button tokens also pair text with a surface and remove the native light
  gradient (B-742), retaining hover, active and disabled cues instead of
  leaving light captions on white buttons.
- **`DataGrid` paints its own `gtk::DrawingArea`** from the shared `DataGridModel`
  (the `TextView`-era grid is gone), with gesture-based cell mapping; the lane
  deliberately refuses the per-cell metric setters with the typed `data_grid_metrics`
  capability, which the spreadsheet example soft-degrades around (B-362, B-437). The
  file manager chose `ListView` when it needed per-row drag rather than fighting the
  grid — a legitimate application-level decision the book documents
  (Chapter 29).
- **`Calendar` is a partial native mapping.** `GtkCalendar` supports a single
  selected date; a user selection emits `CalendarDateSelected` with a
  one-element `selected_dates` list, while a programmatic selection is silent.
  GTK follows the locale's week start and does not enforce selectable bounds,
  support range/multiple selection or clearing, or report month-navigation
  events. Those requests return named `UnsupportedCapability` errors where the
  setter can identify them. GTK runtime calendar contracts are verified
  with 435/435 assertions under Xvfb (shipped in B-722); the Win32 mapping is
  tracked separately as B-723.
- **`ColorDialog` and `FontDialog` are recent and modal-only.** Since B-1450 they open
  `gtk::ColorDialog` and `gtk::FontDialog` and answer with one `ColorSelected` or
  `FontSelected`; there are no live `ColorChanged`/`FontChanged` previews on this
  lane. The table above predates them and omits them.

| Linux · GTK4 |
|:---:|
| [![GTK4 GroupBox rendering with a checkbox child on Linux](../../docs/screenshots/linux/widgets/gui_widget_group_box.png)](../../docs/screenshots/linux/widgets/gui_widget_group_box.png)<br><sub>GTK4 GtkFrame with Adwaita Styling</sub> |

*Figure 20.2: The GroupBox example on the GTK4 lane — a Frame rendering the same shared spec as the Win32 capture in Chapter 19 (gui_widget_group_box).*

## Signals: the queueing discipline

Every signal handler in `crates/native-gui-gtk/src/lib.rs` does the same two-step dance:

1. Extract the payload from the GTK object (row index, text, boolean).
2. Push a `UiEvent` onto the backend's event queue — **never** call back into
   application code directly.

The queue is drained by `wait_event`/`poll_event`, which then applies Chapter 9's
processing order. This indirection is why GTK signal semantics never leak into
application code: by the time your handler runs, the event is normalized, ordered,
and safe to act on. It also protects against *re-entrancy*: code being called
again while it is still in the middle of running. Imagine your handler changes a
list, the change fires another signal, and that signal calls your handler again
before the first call finished. With the queue, that second signal just waits its
turn.

## The event loop

- **Initialization.** Behind `gtk-backend`, `app::run` calls `gtk4::init()` and
  derives a normalized application id from the window title — every GTK app is a
  `GtkApplication`, and the id keeps multiple runs addressable by the desktop shell.
- **Blocking wait.** `wait_event` drains the queued `UiEvent`s first; when the queue
  is empty it iterates the main context (`MainContext::iteration(true)`), with a
  guard against parking forever when no sources exist (the no-sources sleep guard —
  a real defect class in GTK event loops, and one this project hit and fixed).
- **Polling.** `poll_event` polls the main context once before draining. GDK delivers
  X input through a source that only becomes *observable* after a poll, so checking
  `pending()` alone left self-driven loops — the paint app's `poll_event` plus idle
  sleep — with no pointer or keyboard input at all. The paint app simply stopped
  responding to the mouse. The canvas screenshot checks (Chapter 25) caught it,
  and the fix is to poll first. The blocking and polling paths now differ only in
  whether they wait.
- **Waking.** `wake_handle` sets an atomic pending marker and calls
  `MainContext::wakeup()`. A blocked `wait_event` then returns the internal
  `TasksPending` marker, which `Ui` consumes while draining worker-posted
  `UiProxy` commands (Chapter 15). The GTK contract test covers this path
  without requiring an organic input event.

## Styling: CSS instead of brushes

Where Win32 paints backgrounds with `HBRUSH`es, GTK composes CSS. The backend
applies shared-model styling (background colors, and — as `B-230` lands — theme
tokens) through CSS on the widget tree. Consequences you can *see*:

- A background color fills the GTK widget's styled area, which includes padding the
  Win32 brush never touches; the same `Color::rgb` yields subtly different coverage
  per lane. This is the origin of Chapter 12's platform note, and the reason
  examples are written tolerant of the difference.
- Container and group-box backgrounds style only the container itself. An earlier
  `.class > *` selector also matched the overlay's content box and painted it
  opaque over nested rows; the Example Browser's themed cards exposed it, and the
  fix landed in the library rather than in the example.
- Themes on GTK are one CSS surface, so applying a `Theme` is closer to native's
  intent than on Win32 — but keep treating theming as best-effort enrichment until
  the capability report says otherwise for your lane version.
- `GtkPopoverMenuBar` exposes the `menubar` CSS node. Targeting a guessed node name
  leaves the menu strip in the desktop theme while the popover follows the app's
  theme; target the real node and its `item` children.
- **Scoped provider lifecycle (`B-962`).** To prevent memory leaks when widgets are
  dynamically styled or removed, the backend retains per-widget provider maps
  (`bg_providers`, `padding_providers`, `flow_padding_providers`, `theme_override_providers`,
  `fit_providers`) and reloads them in place. On widget teardown, `remove()` unregisters
  each provider from the display with `style_context_remove_provider_for_display`.

| Linux · GTK4 |
|:---:|
| [![GTK4 ComboBox (DropDown) in default Adwaita style on Linux](../../docs/screenshots/linux/widgets/gui_widget_combo_box.png)](../../docs/screenshots/linux/widgets/gui_widget_combo_box.png)<br><sub>GTK4 GtkDropDown Widget</sub> |

*Figure 20.3: A ComboBox — a `gtk::DropDown` since the GTK 4.10 migration — in the default Adwaita style: CSS owns the visuals that Win32 paints with brushes and WM_CTLCOLOR messages (gui_widget_combo_box).*

## Accessibility metadata

GTK4 exposes accessibility properties through the `Accessible` interface. The
backend applies a shared widget's optional accessible name and description with
`gtk::accessible::Property::Label` and `Property::Description` at creation time,
and repeats the same operation when `Ui::set_accessible_name` or
`Ui::set_accessible_description` is called. GTK supplies the role from the native
control class, so the shared role table does not replace GTK's native semantics.

For dynamic updates, `ValueChanged` maps to GTK's `ValueNow` and `ValueText`
properties, and `TextChanged` refreshes the accessible text value for editable
controls. Both changes also send a medium-priority `GtkAccessible` announcement
from the top-level window. GTK focus remains native: `grab_focus` changes the
focused control and GTK reports that transition through AT-SPI. Announcements
use the GTK 4.14 API, so the GTK backend now requires GTK 4.14 or newer.

> **Platform note.** An Xvfb run with a registered PyAT-SPI listener queried the
> updated text and numeric values and observed `text-changed`, `accessible-value`,
> focused-state, and announcement events. This verifies protocol-level delivery,
> not Orca speech. The separate AT-SPI tree artifact for the canvas and button
> example shipped under B-205 with complete protocol-level verification.

## Focus, clipboard, dialogs

- **Focus (`B-224`)**. `set_can_focus`/`grab_focus` apply the shared model;
  `EventControllerFocus` enter/leave transitions report `FocusChanged`. As with
  Win32, the shared record stays truthful because the lane reports transitions as
  events (Chapter 9).
- **Clipboard (`B-052`, `B-963`)**. Real OS clipboard via
  `Display::default().clipboard()` — `set_text` for copy, `read_text_async` driven
  by a bounded main-context iteration for headless-safe paste. To eliminate re-entrant
  nested event loop pumping during paste operations, local clipboard copies populate an
  internal cache (`cached_clipboard_text`) so in-process reads return synchronously
  without iteration, while external reads pump an isolated thread-default `MainContext`
  capped at 50 iterations.
- **Dialogs.** The confirm flow builds a modal `gtk::AlertDialog` (`Yes`/`No`
  buttons, Yes first so its response index 0 is the confirmation) parented to the
  first window; `choose`'s callback pushes `UiEvent::DialogResponse`. The 4.10
  replacements are the lane's rule — `gtk::FileDialog` for the file chooser
  (`open`/`select_folder`) and `gtk::AlertDialog` for the alert widget, whose
  severity title heads the dialog and whose message becomes its body (the modern
  dialog has no message-type icon; Chapter 11).

| Linux · GTK4 |
|:---:|
| [![GTK4 Entry with focus ring and typed text on Linux](../../docs/screenshots/linux/widgets/gui_widget_text_input.png)](../../docs/screenshots/linux/widgets/gui_widget_text_input.png)<br><sub>GTK4 GtkEntry Control</sub> |

*Figure 20.4: A gtk::Entry with the Adwaita focus ring; changed/activate signals feed TextChanged and TextSubmitted through the queueing discipline above (gui_widget_text_input).*

## Debugging checklist

1. **Blank or missing widget?** Check the `create_widget` arm first: a `ListBox`
   row insertion on `set_items` is a different call path than `create_widget`, and
   forgetting the populating arm is the classic first-cut bug.
2. **Event never arrives?** GTK signals fire on the object; if your handler is
   attached to a *different* object than the one you mutate (a common scrolled-window
   nesting mistake), the queue never sees it.
3. **Deadlocked or frozen loop?** The main-context iteration guard and wake hook are
   the two suspects; a `wait_event` with no sources must not park.
4. **Pixels off?** It is CSS: inspect the widget's style classes and padding before
   suspecting the shared model.
5. **Selection indices mismatch after a rebuild?** You rebuilt rows instead of
   updating selection (Chapter 13) — GTK resets selection on `remove_all`.

## Signal wiring catalog

The signals each mapping connects and the event each produces — the lane's
integration surface in one table (verified against `crates/native-gui-gtk/src/lib.rs`):

| GTK signal | Widgets | UiEvent produced |
|---|---|---|
| `clicked` / `activate-link` | Button, LinkButton (activation) | `Clicked` / `LinkActivated` |
| `toggled` | CheckButton (checkbox/radio) | `Toggled { checked }` |
| `value-changed` | Scale, SpinButton | `ValueChanged { value }` |
| `day-selected` | DatePicker popover | `DateChanged { iso_date }`; matching programmatic sync is silent |
| `day-selected` | Calendar | `CalendarDateSelected { date, selected_dates: [date] }`; matching programmatic sync is silent |
| `selected` | DropDown (ComboBox) | `SelectionChanged { selected, index }` |
| `changed` (text) | Entry, TextView buffer | `TextChanged { text }` |
| `activate` | Entry | `TextSubmitted { text }` |
| `switch-page` | Notebook (Tabs) | `SelectionChanged { index }` |
| `row-selected` / `row-activated` | ListBox (lists, trees, data lists) | `SelectionChanged` / `Activated` |
| `close-request` | ApplicationWindow | `WindowClosed` (unguarded) or `CloseRequested` (guarded; default close stopped) |
| `notify::default-width` / `notify::default-height` | ApplicationWindow | `WindowResized` |
| gesture controllers (`GestureClick`, focus controllers) | DrawingArea (Canvas), grid views | `PointerDown/Move/Up`, `KeyDown/KeyUp`, focus transitions |
| drop/drag controllers | row widgets with `set_row_drag`, file drops with `set_file_drop_target` | `DragStarted` / `Dropped`, `FileDropped` (paths parsed from `GdkFileList`, `gio::File`, or URI lists) |
| StatusNotifierItem (D-Bus) | `org.kde.StatusNotifierItem` + `com.canonical.dbusmenu` | `Clicked`, `Activated`, `MenuItemSelected` |

LinkButton connects GTK's `activate-link` signal and returns `glib::Propagation::Stop`,
ensuring that the application receives `LinkActivated` while preventing uninspected,
arbitrary URI launches by the host desktop shell (`B-961`). Canvas teardown under X11
invokes `destroy_x11_child_window()` with an explicit `XDestroyWindow` call to guarantee
that embedded native X11 window resources are freed synchronously on removal (`B-964`).

For file drops (`B-1383`), the GTK lane registers a `gtk::DropTarget` accepting
`GdkFileList`, `gio::File`, and `String` with `gdk::DragAction::COPY | gdk::DragAction::MOVE`.
This ensures drops from external Linux file managers (Nautilus, Thunar, Dolphin) and
browser downloads correctly resolve absolute file paths and parse `file://` URIs into
`UiEvent::FileDropped` events.

System tray icons (`B-1387`) export an `org.kde.StatusNotifierItem` over the session D-Bus
with an associated `com.canonical.dbusmenu` service, falling back to a crisp 24×24 ARGB stock
pixmap when `IconName` is unset. Clicking the tray icon emits `UiEvent::Clicked` / `Activated`,
allowing minimized or hidden windows to be restored cleanly.

The row-drag controllers handle a GTK detail that is easy to miss. A
`GtkListBox` selects a row on button *release*, and a drag cancels that
release, so a drag source that only reads the current selection never starts
from an unselected row. The lane's `prepare` handler selects the row under the
pointer first. Row contents carry the exact-index drop targets, and a
list-level target catches drops below the last row or onto an empty list. That
target reports the row count, which appends. Per-widget background CSS skips
`row` children (`.cls > *:not(row)`), and the theme paints `row:selected` with
the accent color, so a filled list still shows its selection (B-811).

Two habits keep this table accurate as the lane grows:

- **One signal, one event push.** Handlers extract the payload and enqueue; no
  branching policy inside signal closures (policy lives in `Ui` and the app).
- **New mapping ⇒ new row here and in `add-widget`'s table.** The two tables moving
  together is how the next porter knows the wiring is expected, not accidental.

## Summary

- GTK fits the shared model more directly than Win32 does: one reference-counted
  object tree, signals that run right away, and one main loop. The backend turns
  every signal into a queued event instead of calling your code from inside GTK.
- Most widget kinds have a plain GTK twin. `RichText` becomes a `GtkTextView` with
  text tags, and `Toolbar` is built from several GTK pieces. `MetalCanvas` (an
  Apple-only graphics surface) is refused. `ColorDialog` and `FontDialog` are still
  refused until native versions land. `TreeView` and `DataGrid` are the composite
  cases still evolving.
- The Calendar handles single-date selection only. Requests it cannot honor, such
  as date bounds or range selection, return named `UnsupportedCapability` errors
  instead of being quietly ignored.
- The loop drains queued events first, then lets GTK's main context run. It never
  parks forever when nothing is scheduled, and worker threads can wake it.
- Styling is CSS. The tokens are the same as on Win32, but what each platform lets
  you restyle differs, so expect small visual differences.
- Focus, clipboard (read asynchronously), and dialogs follow the shared rules
  using GTK's own mechanisms.

## Try it

1. Read the `create_widget` match in `crates/native-gui-gtk/src/lib.rs` and locate the three
   composite widgets (TreeView, DataGrid, VulkanCanvas). For each, write one
   sentence on which shared-model contract is *not yet* fully native.
2. Run the widget examples headlessly with the repository script
   (`bash scripts/run_widget_examples_headless.sh`) and watch which examples are
   included — the list is the lane's smoke surface.
3. Take the clipboard path: set text with `Ui::copy_to_clipboard`, quit, and paste
   in another GTK app. Then read the async-read implementation and explain the
   bounded-iteration guard to a colleague.

*Sources:* `crates/native-gui-gtk/src/lib.rs`, `crates/native-gui-core/src/events.rs`, `crates/native-gui-core/src/ui.rs` (computed
layout hooks), `Cargo.toml`,
`crates/native-gui/tests/gtk_contracts.rs`, `apps/native-gui-examples/examples/gui_widget_calendar.rs`,
`docs/guides/backend-development.md`,
`.github/skills/add-widget/SKILL.md` (mapping table),
`scripts/run_widget_examples_headless.sh`, `docs/backlog.md` (`B-205`,
`B-720`, `B-727`, `B-734`, `B-735`).

**Next:** [Chapter 21 — Cocoa: Real Controls on macOS](ch-21-cocoa-backend.md) →
