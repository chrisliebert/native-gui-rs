# Chapter 20 — GTK4: Real Controls on Linux

The GTK4 lane is the project's Linux story and, in many ways, its most direct: GTK's
object model maps almost one-to-one onto the shared widget vocabulary, signals map
naturally onto `UiEvent`, and CSS does the styling that Win32 does with brushes. The
differences that remain are the interesting ones — signal lifetimes, container
semantics, main-context iteration — and this chapter walks them methodically so that
your first GTK debugging session is a short one.

**In this chapter:**

- The GTK4 object model in three sentences.
- The widget mapping table (what each `WidgetKind` becomes).
- Signals → events: the queueing discipline.
- Styling: CSS instead of brushes.
- The event loop: `gtk4::init`, main-context iteration, and waking it.
- Focus, clipboard, dialogs, and the GTK-specific gotchas.
- The debugging checklist.

## The object model, briefly

If you know Rust's `Rc` and observer patterns, you know GTK: every widget is a
reference-counted `GObject` in a single-threaded tree; every interaction is a
**signal** (`connect_clicked`, `connect_changed`, `connect_activate`, …) that runs
your closure synchronously; and the whole UI lives inside the GTK **main context**,
which the application iterates to dispatch events. There is no per-window procedure
and no message queue of your own — the context *is* the loop. Everything below
follows from those three facts.

## The widget mapping

The backend's `create_widget` is a match over `WidgetKind`. The verified mappings
(kept in the `add-widget` skill and tested by the example suite):

| `WidgetKind` | GTK4 widget | Event wiring |
|---|---|---|
| `Window` | `gtk::ApplicationWindow` | `close-request` → `WindowClosed`; size notify → `WindowResized` |
| `Container` | `gtk::Box` in a `gtk::ScrolledWindow` | — (scroll flags applied to the scrolled window) |
| `GroupBox` | `gtk::Frame` wrapping a `gtk::Box` | — |
| `SplitPane` | `gtk::Paned` | — |
| `Label` | `gtk::Label` | — |
| `Button` | `gtk::Button` | `clicked` → `Clicked` |
| `RadioButton` | `gtk::CheckButton` in a per-parent radio group (B-339) | `toggled` → `Toggled` |
| `Checkbox` | `gtk::CheckButton` | `toggled` → `Toggled` |
| `Slider` | `gtk::Scale` | `value-changed` → `ValueChanged` |
| `SpinBox` | `gtk::SpinButton` | `value-changed` → `ValueChanged` |
| `Separator` | `gtk::Separator` | — |
| `Tabs` | `gtk::Notebook` | `switch-page` → `SelectionChanged` |
| `Image` | `gtk::Picture` | — |
| `DatePicker` | `gtk::Entry` (formatted) with a calendar-icon popover calendar (B-351) | `changed` on settled, real dates → `DateChanged` |
| `LinkLabel` | `gtk::LinkButton` | `clicked`/activation → `LinkActivated` |
| `ListView` | `gtk::ListBox` | `row-selected` → `SelectionChanged` |
| `TreeView` | `gtk::ListBox` with indented rows | `row-selected` → `SelectionChanged` |
| `DataList` | `gtk::ListBox` | `row-selected` → `SelectionChanged` |
| `DataGrid` | `gtk::TextView`-based grid | gesture-based cell events (see below) |
| `TextInput` | `gtk::Entry` | `changed` → `TextChanged`; `activate` → `TextSubmitted` |
| `TextArea` | `gtk::TextView` in a scrolled window | buffer changes → `TextChanged` |
| `ComboBox` | `gtk::DropDown` (string list) | `notify::selected` → `SelectionChanged` (with index) |
| `ProgressBar` | `gtk::ProgressBar` | — |
| `Canvas` | `gtk::DrawingArea` | drawing func replays the scene; controllers emit pointer/key events |
| `VulkanCanvas` | `gtk::DrawingArea` + native window handle | handle surfaced for Wayland/X11 surface creation; `draw_demo_cube` paints a cairo fallback cube on the area's draw func and hides the host child window while it owns the canvas |
| `FileChooserDialog` | `gtk::Button` opening `gtk::FileChooserDialog` | selection → `SelectionChanged` |
| `AlertDialog` | `gtk::Button` opening `gtk::MessageDialog` | severity mapped to `MessageType` |

Two mappings deserve a note because they reveal design decisions:

- **`TreeView` and `ListView` are both `ListBox`-based** in the current first cut.
  Trees render as selectable indented rows (Chapter 13's honesty note); migrating to
  `gtk::TreeView`/`TreeStore` or an expander-based list is tracked in the roadmap
  (`FS-006`). The shared model does not pretend the first cut is a full tree widget
  — but the *contract* (selection by index, `set_tree_items` content) holds today.
- **`DataGrid` uses a `TextView`** with a `GestureClick` for cell mapping
  (single press → `SelectionChanged` with first-column text + line index; double
  press → `Activated`), and in-place editors overlay entries. It is the lane's most
  composite widget; the file manager chose `ListView` when it needed per-row drag
  rather than fighting the grid — a legitimate application-level decision the book
  documents honestly (Chapter 29).

![GTK4 GroupBox rendering with a checkbox child on Linux](../../docs/screenshots/linux/widgets/gui_widget_group_box.png)
*Figure 20.1: The GroupBox example on the GTK4 lane — a Frame rendering the same shared spec as the Win32 capture in Chapter 19 (gui_widget_group_box).*

## Signals: the queueing discipline

Every signal handler in `linux_gtk.rs` does the same two-step dance:

1. Extract the payload from the GTK object (row index, text, boolean).
2. Push a `UiEvent` onto the backend's event queue — **never** call back into
   application code directly.

The queue is drained by `wait_event`/`poll_event`, which then applies Chapter 9's
processing order. This indirection is why GTK signal semantics never leak into
application code: by the time your handler runs, the event is normalized, ordered,
and safe to act on. It also protects against GTK's re-entrancy hazards — a signal
fired while widgets are mid-mutation becomes a queued event instead of a reentrant
call stack.

One mapping is deliberately early. The keyboard bridge (Chapter 9's CAP-002c
contract) runs its `EventControllerKey` in the **capture** phase, so the lane
reports a raw stroke before the control's own handlers consume it — a `GtkEntry`'s
input context swallows the press while it commits the text, and a bubble-phase
controller would only ever see the release. The same handler resolves registered
application accelerators before reporting, so a stroke a menu claims produces
`MenuItemSelected` and no `KeyDown`/`Char`, exactly like the Win32 subclass bridge.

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
  sleep — with no pointer or keyboard input at all; the canvas surface evidence lane
  (`B-303`, Chapter 25) surfaced the starvation and this release fixes it. The
  blocking and polling paths now differ only in whether they wait.
- **Waking.** The wake hook requests a main-context wakeup, so a worker's
  `UiProxy` post interrupts a parked loop (Chapter 15). This is the GTK half of the
  `B-149` condvar/wake design that Mock also implements.

## Styling: CSS instead of brushes

Where Win32 paints backgrounds with `HBRUSH`es, GTK composes CSS. The backend
applies shared-model styling (background colors, and — as `B-230` lands — theme
tokens) through CSS on the widget tree. Consequences you can *see*:

- A background color fills the GTK widget's styled area, which includes padding the
  Win32 brush never touches; the same `Color::rgb` yields subtly different coverage
  per lane. This is the origin of Chapter 12's platform note, and the reason
  examples are written tolerant of the difference.
- Themes on GTK are one CSS surface, so applying a `Theme` is closer to native's
  intent than on Win32 — but keep treating theming as best-effort enrichment until
  the capability report says otherwise for your lane version.

![GTK4 DropDown in default Adwaita style on Linux](../../docs/screenshots/linux/widgets/gui_widget_combo_box.png)
*Figure 20.3: A `GtkDropDown` in the default Adwaita style — CSS owns the visuals that Win32 paints with brushes and WM_CTLCOLOR messages (gui_widget_combo_box).*

## Accessibility metadata

GTK4 exposes accessibility properties through the `Accessible` interface. The
backend applies a shared widget's optional accessible name and description with
`gtk::accessible::Property::Label` and `Property::Description` at creation time,
and repeats the same operation when `Ui::set_accessible_name` or
`Ui::set_accessible_description` is called. GTK supplies the role from the native
control class, so the shared role table does not replace GTK's native semantics.

Drawing areas are the honest exception. `GtkDrawingArea` has no accessible
implementation upstream, so a `Canvas` or `VulkanCanvas` cannot be named: the
creation path skips the property write (it would be a silent no-op) and the live
setters report the typed `GuiError::UnsupportedCapability` instead of pretending
the name reached the tree. The raw-GTK reproducers and the resulting AT-SPI tree
are captured in `docs/accessibility/gtk-atspi-2026-09-19.txt`.

> **Platform note.** The property mapping is compile-verified and the AT-SPI tree
> artifact for the accessibility demo now exists (B-205); the drawing-area limit
> above is tracked as B-499. The application node itself announces the name
> derived from the application id (B-500) — the backend pumps the GLib main
> context directly, so it sets the program name that `g_application_run` would
> otherwise have initialized.

## Focus, clipboard, dialogs

- **Focus (`B-224`)**. `set_can_focus`/`grab_focus` apply the shared model;
  `EventControllerFocus` enter/leave transitions report `FocusChanged`. As with
  Win32, the shared record stays truthful because the lane reports transitions as
  events (Chapter 9).
- **Clipboard (`B-052`)**. Real OS clipboard via
  `Display::default().clipboard()` — `set_text` for copy, `read_text_async` driven
  by a bounded main-context iteration for headless-safe paste. That last phrase is
  borrowed from the implementation because it matters: clipboard reads are
  asynchronous in GTK4, and the backend resolves them without blocking the loop
  forever.
- **Dialogs.** The confirm flow builds a modal `gtk::AlertDialog`
  (`buttons(["Yes", "No"])`) parented to the first window and pushes
  `UiEvent::DialogResponse` from its `choose` callback.
  File choosers use `gtk::FileDialog` behind the shared widget;
  alert levels map to `MessageType` severities on the alert display
  (Chapter 11).

![GTK4 Entry with focus ring and typed text on Linux](../../docs/screenshots/linux/widgets/gui_widget_text_input.png)
*Figure 20.2: A gtk::Entry with the Adwaita focus ring; changed/activate signals feed TextChanged and TextSubmitted through the queueing discipline above (gui_widget_text_input).*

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
integration surface in one table (verified against `linux_gtk.rs`):

| GTK signal | Widgets | UiEvent produced |
|---|---|---|
| `clicked` | Button, LinkButton (activation) | `Clicked` / `LinkActivated` |
| `toggled` | CheckButton (checkbox/radio) | `Toggled { checked }` |
| `value-changed` | Scale, SpinButton | `ValueChanged { value }` |
| `changed` | Entry (date form) | `DateChanged` |
| `notify::selected` | DropDown | `SelectionChanged { selected, index }` |
| `changed` (text) | Entry, TextView buffer | `TextChanged { text }` |
| `activate` | Entry | `TextSubmitted { text }` |
| `switch-page` | Notebook (Tabs) | `SelectionChanged { index }` |
| `row-selected` / `row-activated` | ListBox (lists, trees, data lists) | `SelectionChanged` / `Activated` |
| `close-request` | ApplicationWindow | `WindowClosed` (after teardown) |
| `notify::default-width` / `notify::default-height` | ApplicationWindow | `WindowResized` |
| gesture controllers (`GestureClick`, focus controllers) | DrawingArea (Canvas), grid views | `PointerDown/Move/Up`, `KeyDown/KeyUp`, focus transitions |
| `EventControllerKey` (capture phase) | every focusable widget | `KeyDown`/`KeyUp` on raw strokes; a stroke claimed by a registered accelerator reports `MenuItemSelected` instead |
| drop/drag controllers | row widgets with `set_row_drag` | `DragStarted` / `Dropped` |

Two habits keep this table honest as the lane grows:

- **One signal, one event push.** Handlers extract the payload and enqueue; no
  branching policy inside signal closures (policy lives in `Ui` and the app).
- **New mapping ⇒ new row here and in `add-widget`'s table.** The two tables moving
  together is how the next porter knows the wiring is expected, not accidental.

## Summary

- GTK maps more directly than Win32: one reference-counted object tree, synchronous
  signals, one main context; the backend queues normalized events instead of
  callbacks.
- The verified mapping table covers all 27 kinds; `TreeView` (indented rows) and
  `DataGrid` (TextView + gesture) are the composite cases with tracked evolution.
- The loop: `gtk4::init`, queue-first `wait_event`, guarded main-context iteration,
  main-context wake hook for worker posts.
- Styling is CSS: same tokens, different coverage than Win32 brushes — expect
  platform-owned details to differ.
- Focus, clipboard (with the async-read pattern), and dialogs each implement the
  shared contracts with GTK-native mechanics.

## Try it

1. Read the `create_widget` match in `src/backend/linux_gtk.rs` and locate the three
   composite widgets (TreeView, DataGrid, VulkanCanvas). For each, write one
   sentence on which shared-model contract is *not yet* fully native.
2. Run the widget examples headlessly with the repository script
   (`bash scripts/run_widget_examples_headless.sh`) and watch which examples are
   included — the list is the lane's smoke surface.
3. Take the clipboard path: set text with `Ui::copy_to_clipboard`, quit, and paste
   in another GTK app. Then read the async-read implementation and explain the
   bounded-iteration guard to a colleague.

*Sources:* `src/backend/linux_gtk.rs`, `docs/backend-development.md`,
`.github/skills/add-widget/SKILL.md` (mapping table),
`scripts/run_widget_examples_headless.sh`.

**Next:** [Chapter 21 — Cocoa: The Road to macOS](ch-21-cocoa-backend.md) →
