# Chapter 9 — Events and Input

![Chapter 9 Illustration](../media/ch09-1792461331044-62c9491c.jpg)

> **The Touch That Leaves a Mark**  
> *In the silent vaults of the shadow archive, metal drawers slide open unprompted, spilling incandescent blue light into the dark. On the manuscript table below, an inked coffee cup has left an indelible fingerprint—a permanent record of human touch left behind in haste alongside an illuminated letter declaring that the archive never forgets.*
>
> **The Engineering Reality**  
> Every mouse click, pointer hover, scroll gesture, and keystroke is an external mark stamped into the system's event queue. Chapter 9 covers Native GUI's input pipeline: intercepting OS messages, projecting screen coordinates into widget hit tests, managing keyboard focus, handling IME composition, and dispatching typed `UiEvent`s cleanly to event listeners.

Events are where a GUI library either tells the truth or loses your afternoons. This
chapter catalogs the full `UiEvent` vocabulary in the version this book tracks, gives
you the delivery APIs and their ordering guarantees, and documents the two input
contracts that trip up even experienced desktop developers: **keyboard ordering
around menu accelerators**, and **IME composition semantics**. Read it once
end-to-end; keep it near you whenever an interaction "doesn't fire."

**In this chapter:**

- The event catalog, by family, with the widget that produces each variant.
- The delivery APIs: `poll_event`, `wait_event`, `dispatch_events`,
  `run_until_closed`, and the routed variants.
- The fixed processing order (tasks → layout → focus → callbacks → handler).
- Keyboard events and the accelerator ordering contract.
- Text input: `Char`, `TextChanged`, and IME `CompositionChanged`.
- Focus bookkeeping and the traversal model.
- Dialog responses, drag-and-drop payloads, and file drops.

## The event catalog

| Windows · Win32 | macOS · Cocoa | Linux · GTK4 |
|:---:|:---:|:---:|
| [![Keyboard and IME event stream on Windows Win32](../../docs/screenshots/windows/widgets/gui_keyboard.png)](../../docs/screenshots/windows/widgets/gui_keyboard.png)<br><sub>Win32 Native</sub> | [![Keyboard and IME event stream on macOS Cocoa](../../docs/screenshots/macos/widgets/gui_keyboard.png)](../../docs/screenshots/macos/widgets/gui_keyboard.png)<br><sub>Cocoa AppKit</sub> | [![Keyboard and IME event stream on Linux GTK4](../../docs/screenshots/linux/widgets/gui_keyboard.png)](../../docs/screenshots/linux/widgets/gui_keyboard.png)<br><sub>GTK4 Adwaita</sub> |

*Figure 9.1: The keyboard and IME demonstration exposes the normalized event stream across Windows Win32, macOS Cocoa, and Linux GTK4 (gui_keyboard).* 

`crates/native-gui-core/src/events.rs` defines `UiEvent` as a single enum. At the tracked version its
variants group into seven families. The table names each variant, the widget or
source that produces it, and the chapter that uses it in context.

### Interaction values

| Variant | Produced by | Notes |
|---|---|---|
| `Clicked { widget_id }` | Button, LinkLabel (also), FileChooserDialog, AlertDialog | `Ui::activate` synthesizes the same event |
| `Toggled { widget_id, checked }` | Checkbox, RadioButton | |
| `TextChanged { widget_id, text }` | TextInput, TextArea | Fires per edit, including IME commits |
| `TextSubmitted { widget_id, text }` | TextInput | Enter pressed; Win32 via a subclass bridge |
| `ValueChanged { widget_id, value }` | Slider, SpinBox | |
| `ProgressChanged { widget_id, value }` | ProgressBar | Usually app-driven |
| `DateChanged { widget_id, iso_date }` | DatePicker | `YYYY-MM-DD` |
| `LinkActivated { widget_id, url }` | LinkLabel | |

### Selection

| Variant | Produced by | Notes |
|---|---|---|
| `SelectionChanged { widget_id, selected, index }` | ListView, DataList, TreeView, Tabs, ComboBox, FileChooserDialog | **Prefer `index` over text** — titles are not unique |
| `MultiSelectionChanged { widget_id, indices }` | ListView, DataList, TreeView in multi-select mode | Set via `Ui::set_selected_indices` |
| `Activated { widget_id, index }` | Row widgets, DataGrid lines | Double-click / `row-activated` |
| `GridCellClicked { widget_id, row, col }` | DataGrid | |
| `GridSelectionChanged { widget_id, selected_ranges }` | DataGrid | `(row, col)` tuples |
| `GridCellEditingStarted/Finished { widget_id, row, col, new_value }` | DataGrid | In-place editing |

### Menus and lifecycle

| Variant | Produced by | Notes |
|---|---|---|
| `MenuItemSelected { menu_id, item_id }` | Menu bar, context menus, accelerators | Accelerators produce *this*, not `KeyDown` (see contract below) |
| `WindowResized { widget_id, width, height }` | Windows | Recompute handled automatically for a registered layout root |
| `WindowClosed { widget_id }` | Windows | After teardown |
| `CloseRequested { widget_id }` | Guarded windows only | Window stays open until your app approves (`set_close_guard`) |
| `DialogResponse { token, confirmed }` | `Ui::show_confirm_dialog` answers | `token` matches the value returned by the call |

### Drag and drop

| Variant | Produced by | Notes |
|---|---|---|
| `DragStarted { widget_id, indices }` | Drag-enabled row widgets | Indices are usually the current selection |
| `Dropped { widget_id, target_index, source_indices }` | Drop-target widgets | The app performs the move through its core model |
| `FilesDropped { widget_id, paths }` | File drop targets | External OS drops (Explorer, Finder, Nautilus); enable with `Ui::set_file_drop_target` |

### Pointer and keyboard

| Variant | Produced by | Notes |
|---|---|---|
| `PointerDown/Move/Up { widget_id, x, y, button }` | Canvas | `x`/`y` arrive as widget-local logical pixels (96-DPI); button is backend-native code |
| `KeyDown/KeyUp { widget_id, key, ctrl, shift, alt }` | Focused widgets | Logical key names, not committed text |
| `Char { widget_id, text }` | Focused widgets | Committed text: keys *and* IME commits; may carry multiple scalars |
| `CompositionChanged { widget_id, text }` | IME-active widgets | `Some(preedit)` during composition, `None` exactly once at end |

For each pointer event, `Ui` converts the backend-provided coordinates once before
returning the event: it divides by
`max(Backend::widget_scale_factor(widget_id), 1.0)`. That method defaults to
`1.0`, so a lane that does not report physical-pixel input passes through
unchanged; values below `1.0` are identity as well. Do not apply
`Ui::logical_pointer_projection` to a returned event. That helper remains for a
raw position that did not come through `UiEvent`. The shared normalization is
not proof of native-lane conformance; the audit and host-gated evidence remain
tracked by B-1020.

### Focus, theme, tasks

| Variant | Produced by | Notes |
|---|---|---|
| `FocusChanged { widget_id, focused }` | `Ui::focus*` calls today; native transitions as lanes land them (B-224) | `Ui` keeps its focus record in sync from it |
| `ThemeChanged { mode }` | Backends with system-theme change events | Informational; the active `Theme` is unchanged until you act |
| `TasksPending` | Backends' wake hook (internal) | Consumed by `Ui`; **never returned to application code** |
| `Task(TaskEvent)` | Background commands via `UiProxy` | Per-task lifecycle payloads (Chapter 15) |

That is the entire vocabulary. If an interaction your app needs has no variant here,
that is a library gap worth filing (the `add-widget` workflow's step 4 exists exactly
for this).

## Delivery: the five runners

Events arrive from backends in a queue. `Ui` offers five ways to consume them, plus
routed variants; pick by ownership model, not taste:

| API | Blocks? | Returns | Use when |
|---|---|---|---|
| `poll_event()` | No | `GuiResult<Option<UiEvent>>` | You drive your own frame loop |
| `wait_event()` | Yes | `GuiResult<UiEvent>` | You own the loop and want to sleep until work arrives |
| `dispatch_events(handler)` | Drains pending | Count of events processed | You want the library to drain and call you per event |
| `dispatch_events_with(handler)` | Same, with `LoopFlow` | Count | Your handler may request exit |
| `run_until_closed(handler)` | Owns the loop | `GuiResult<()>` | The classic app loop (pre-`App` style) |

Plus `run_until_closed_with`, `run_routed`, and `dispatch_routed` (Chapter 7). All of
them apply the following order to every event before your handler sees it.

### The fixed processing order

1. **Background task commands are applied.** Anything a worker posted through a
   `UiProxy` lands *before* the backend event that woke the loop — worker results
   never lose a race against the user action that prompted them.
2. **Layout recomputes** if the event was a resolvable window resize and a layout
   root is registered.
3. **Focus bookkeeping** updates `Ui`'s internal record from `FocusChanged` events.
4. **Registered callbacks run** (`Ui::on_window_close`, `on_window_resize`,
   `on_menu_item_selected`) — in registration order per id.
5. **Your handler runs** (closure or `App::update`), last.

Steps 1–4 are contract, not implementation detail: applications rely on all four
(e.g., "my close callback modified the document before `update` observed the event").

### Handling events without re-entrancy

A handler can call any `Ui` method — including ones that generate *more* events
(`activate` fires `Clicked`; `show_confirm_dialog` eventually fires
`DialogResponse`). The library's dispatch borrows the widget maps during the call,
so the safe pattern — used by every application example — is **translate, then
act**: the handler records what should happen into local flags or your model, and the
side effects run after the dispatch pass returns. Chapter 6's notepad loop is the
reference implementation.

```mermaid
sequenceDiagram
    participant OS as Operating System<br/>(WinProc / GDK / AppKit)
    participant BE as Platform Backend
    participant Q as Ui Event Queue<br/>(FIFO)
    participant UI as Ui::<br/>dispatch_events
    participant APP as Application<br/>Handler

    OS->>BE: Native Event (WM_COMMAND / key-press / mouse-down)
    BE->>BE: Normalize to UiEvent enum
    BE->>Q: push_back(UiEvent)
    Note over BE,Q: Fast return to OS pump<br/>(Zero Re-entrancy)
    
    UI->>Q: drain()
    loop For each queued event
        UI->>APP: on_event(&mut self, event)
        APP->>APP: Translate to App Action / Mutate State
    end
```
*Figure 9.2: The Event Normalization and Non-Reentrant Dispatch Lifecycle: OS message pumps push normalized `UiEvent` records to an internal FIFO queue before user handlers execute.*

## Keyboard

Two ordering contracts govern keyboard input, and they are the kind of detail this
book exists to write down.

### Accelerators shadow key events — partly

> A stroke claimed by a menu accelerator reports `MenuItemSelected` **instead of**
> `KeyDown` and produces no `Char`. Its **`KeyUp` is still delivered** so apps can
> clear pressed-key state.

If you are implementing a shortcut system, this is the contract to internalize: you
cannot observe a menu-claimed stroke as a key event, but you can always observe its
release. For text strokes that produce input, the order is `KeyDown` → `Char` →
`KeyUp` — `KeyDown` before the text it produces, `KeyUp` after.

### Text controls keep their editing keys

> While a `TextInput`/`TextArea` holds focus, the editing strokes —
> `Ctrl+C/X/V/Z/Y/A`, `Delete`, `Backspace` — never fire a registered accelerator.
> The control handles them natively; every other stroke keeps the precedence above.

This is the FS-312 exception (B-486), and it exists because the two behaviors would
collide: Win32 processes the control's key before the pump resolves menu
accelerators, so without the rule `Ctrl+V` in a rename field would paste text *and*
run the app's file Paste. GTK behaves this way natively (the focused widget claims
those keys before application accelerators); the Win32 pump implements the same rule
explicitly (`is_text_editing_stroke`). Function keys, `Alt` combinations, and
strokes from non-text widgets keep the full precedence contract, so `F2`, `F5`, or
`Ctrl+Shift+N` still reach the app from anywhere — including from a focused field.

### `key` is not text

`KeyDown.key` is the backend's **logical key name** — not layout-committed text.
Alongside it, modifiers arrive as booleans (`ctrl`, `shift`, `alt`). Use key events
for commands and navigation (arrows, Enter, Escape); use `Char` for text. An
application that types from `KeyDown.key` will behave differently under a French
AZERTY layout, and reviewers in this project will notice.

## Text input and IME

Text input has three layers, and smooth international input depends on keeping them
distinct:

- **`Char`** — committed text. Exactly one `Char` per commit; the payload may hold
  more than one scalar (IME result strings, dead-key sequences). A commit can arrive
  *without* a preceding `KeyDown` (an IME candidate picked with the pointer).
- **`TextChanged`** — the control's value changed. Standard text controls report
  their value through this on top of the commit; backends observe the platform's IME
  result for those controls (Win32 `GCS_RESULTSTR`, GTK's widget input context), so
  you do not need a per-control text path.
- **`CompositionChanged`** — preedit state. `Some(preedit)` while a composition is
  active (possibly empty at the very start), `None` exactly once at the end, for both
  commits and cancels. Repeated preedits with identical text are de-duplicated.

The one rule that surprises people:

> A commit produces both a `Char` and the ending `None` — and the **relative order
> is platform-defined** (Win32 commits before the end marker; GTK clears the preedit
> first). Treat both signals independently; never rely on their order.

And the one rule that keeps you safe in the other direction: **do not write text into
a focused input per frame.** Doing so can reset an in-progress composition — which is
exactly why `Bindings` is one-way and why the todo-board review (`B-016`) treated
per-frame input echo as a bug. If your app must reflect model state into a focused
input, do it on commit (`Char`/`TextSubmitted`), not on a timer.

## Focus

Focus is a shared model with per-lane application in progress. What exists today in
the shared layer, per `crates/native-gui-core/src/focus.rs` and the `Ui` API:

- **Per-kind defaults** — an exhaustive table: interactive controls focusable
  (buttons, inputs, lists, canvas), decoration/static kinds not (labels, separators,
  progress bars, windows, containers). Adding a `WidgetKind` fails to *compile* until
  its default is chosen — a pattern the project uses wherever exhaustiveness guards
  a contract.
- **Per-widget override** — `Ui::set_focusable(id, bool)`, resolved by
  `WidgetSpec.focusable`; `Ui::is_focusable(id)` reads the resolution.
- **Programmatic focus** — `Ui::focus(id)`, `Ui::focused()`, and deterministic
  traversal via `Ui::focus_next()` / `Ui::focus_previous()`; `Ui::focus_order()`
  exposes the tab order the traversal uses.
- **The event** — `FocusChanged { widget_id, focused }`; `Ui` keeps its record in
  sync from it, so a native focus change and a programmatic one are indistinguishable
  to your app.

> **Honesty.** Programmatic focus and the model are shared-model functionality;
> *native* focus application per lane (GTK `grab_focus`, Win32 `SetFocus`, Cocoa
> `makeFirstResponder`) is tracked under `B-224`, with the Win32 and GTK mechanics
> described in `docs/guides/backend-development.md`. The API returns
> `UnsupportedCapability` on a lane that cannot honor it rather than pretending.

| Windows · Win32 | macOS · Cocoa | Linux · GTK4 |
|:---:|:---:|:---:|
| [![Focus traversal and tab order on Windows Win32](../../docs/screenshots/windows/widgets/gui_taborder.png)](../../docs/screenshots/windows/widgets/gui_taborder.png)<br><sub>Win32 Native</sub> | [![Focus traversal and tab order on macOS Cocoa](../../docs/screenshots/macos/widgets/gui_taborder.png)](../../docs/screenshots/macos/widgets/gui_taborder.png)<br><sub>Cocoa AppKit</sub> | [![Focus traversal and tab order on Linux GTK4](../../docs/screenshots/linux/widgets/gui_taborder.png)](../../docs/screenshots/linux/widgets/gui_taborder.png)<br><sub>GTK4 Adwaita</sub> |

*Figure 9.3: Form focus traversal (gui_taborder) across Windows Win32, macOS Cocoa, and Linux GTK4. The macOS and Linux captures show the disabled Legacy renderer checkbox, the non-focusable Delete button, and the focus status line. The Linux capture also shows the full tab order, Full name → Email → Send release notes → Plan → Save, which skips both of those controls. The committed Windows capture predates later layout fixes: its labels, fields and buttons overprint, so the skipped controls and the order line cannot be read there. It is pending a Windows recapture (backlog B-1396).*

## Dialogs, drops, and lifecycle payloads in practice

Three payload-bearing families from the catalog, with their practical contracts:

- **`DialogResponse { token, confirmed }`** — `Ui::show_confirm_dialog(title,
  message)?` returns a token; the answer arrives later as an event with that token.
  Multiple dialogs can be in flight; the token is how you know which one was
  answered. On GTK the dialog is a modal `gtk::AlertDialog` parented to the first
  window; on Win32 it is a blocking `MessageBoxW` answer queued as an event; on
  Cocoa it presents a native `NSAlert` modal — same
  contract, different mechanics.
- **`DragStarted` / `Dropped`** — payloads carry *indices*, never objects. The app
  translates indices through its own model and performs the move; see the file
  manager (Chapter 29) for the reference flow, including cross-widget drops
  (dragging rows from a grid onto a folder tree).
- **`FilesDropped`** — the OS shell's contribution: absolute paths of files dropped
  onto a widget you marked with `Ui::set_file_drop_target`. This is the one event
  family with no WidgetSpec-driven opt-in on the *source* side: the files come from
  outside your application entirely.

## Testing events

The Mock backend is how all of this stays verifiable: tests push synthetic events
onto the queue (`MockBackend::push_event`) and then exercise the exact runner the
application uses — `ui.dispatch_events(...)`, `ui.wait_event()`, or `run_routed` —
asserting on both the events observed and the widget state afterwards. The
repository's functional suite (`crates/native-gui/tests/functional_flow.rs`) does this at widget-family
level, and the mock walkthroughs do it at application level. Chapter 24 teaches the
recipe; the important idea for this chapter: **every contract above is tested
headlessly**, which is why they can be stated with confidence in a book.

## Three loop skeletons you will actually write

Every application shape reduces to one of three loops. Knowing which one you are
in explains most "why didn't my event fire" questions before they start.

**1. The bootstrap loop (`app::run`).** Preferred for new code. You implement
`App::update`; the library owns construction, ordering, and teardown:

```rust
fn main() -> GuiResult<()> { app::run("My App", MyApp::default()) }
```

Order of operations per event is fixed (this chapter's list); you cannot accidentally
drop the layout recompute or skip the task drain.

**2. The classic loop (`run_until_closed`).** The pre-`App` idiom, still the right
choice when construction itself is conditional (dialogs-as-apps, tests that build
idempotently) or when you want one closure over everything:

```rust
ui.run_until_closed(|ui, event| {
    match event {
        UiEvent::WindowClosed { .. } => return Ok(LoopFlow::Exit),
        UiEvent::Clicked { widget_id } if *widget_id == save => { /* act */ }
        _ => {}
    }
    Ok(LoopFlow::Continue)
})?;
```

**3. The manual frame loop (`poll_event`).** For apps "that drive their own
cadence" — animation frames, simulations, integration with an external reactor —
poll on your schedule, handle what is there, and do your frame work between polls.
Remember that queued `UiProxy` commands apply inside the poll, so worker results
still arrive even without a blocking wait.

What you should **not** write: a loop that calls `dispatch_events` in a tight
`while` with a `sleep(16ms)` to avoid blocking. That shape predates the runners,
wastes wakeups, and — worse — hides the moment when there is genuinely nothing to
do. If you think you need it, you want `wait_event()` (option 2's engine, exposed
directly) or the debounce pattern (Chapter 16).

## Summary

- `UiEvent` is one enum with seven families: interaction, selection, menus/lifecycle,
  drag-and-drop, pointer/keyboard, focus/theme/tasks, and background-task payloads.
  `TasksPending` never reaches application code.
- Five runners deliver events; all apply the same order: task commands → layout →
  focus bookkeeping → callbacks → your handler.
- Handlers translate; side effects act after the pass (no re-entrancy).
- Accelerator-claimed strokes report `MenuItemSelected`, no `KeyDown`/`Char`, but
  always a `KeyUp`; text strokes order `KeyDown` -> `Char` -> `KeyUp`.

## Continuous Input Virtualization Algebra

The event model currently projects all spatial input (mouse, touch, stylus) into a 2-dimensional affine pointer event (`PointerDown/Move/Up`). A formal evaluation reveals this algebra is theoretically deficient for spatial computing and multi-touch: it truncates continuous metrics (stylus pressure, tilt, N-point touch tensors) into a single scalar coordinate pair. Future revisions must adopt a **Continuous Input Tensor Algebra** to support semantic virtualization of these high-dimensional input streams.
- IME: `CompositionChanged` brackets a composition, `Char` carries commits, and the
  commit/end-marker order is platform-defined — treat them independently and never
  echo text into a focused input per frame.
- Focus has a compiled exhaustiveness-guarded default table, an override, traversal,
  and a sync event; native application status is tracked (`B-224`).
- Mock makes every contract in this chapter testable without a display.

## Try it

1. Write a Mock test that pushes `KeyDown`, `Char`, and `KeyUp` in order and asserts
   your handler observes them in that order; then push a `MenuItemSelected` and
   verify your command path handles it while ignoring the missing `KeyDown`.
2. Take the todo board's input handling and find the exact lines that implement the
   "echo only on commit" rule from `B-016`. Replace them mentally with a per-frame
   `set_text` and write the comment you would leave in a review explaining the bug.
3. Implement a two-dialog confirm flow (two `show_confirm_dialog` calls before either
   is answered is legal) and route both `DialogResponse` events correctly by token.

*Sources:* `crates/native-gui-core/src/events.rs`, `crates/native-gui-core/src/ui.rs` (runners, dialogs, focus APIs), `crates/native-gui-core/src/focus.rs`,
`docs/reference/widget-reference.md` (event notes), `examples/gui_keyboard.rs`,
`examples/gui_event_dispatch.rs`.

**Next:** [Chapter 10 — Menus, Shortcuts, and Context Menus](ch-10-menus-and-shortcuts.md) →
