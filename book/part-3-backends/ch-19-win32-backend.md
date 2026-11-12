# Chapter 19 — Win32: Real Controls on Windows

![Chapter 19 Illustration](../media/ch19-1792464117812-350f8ebf.jpg)

> **The Reckoning of the Bridge**  
> *A cloaked traveler traverses a stone bridge spanning a foggy abyss, approaching an ancient arch carved with Roman numeral "XIX". From the mist, spectral figures of past trials reach out with gavels and legal scrolls, while broken hourglasses litter the crossing. In the darkness below the arches, watchful eyes gleam, testing the traveler's footing on every mossy paving stone.*
>
> **The Engineering Reality**  
> Win32 is an old bridge. Programs written for Windows decades ago still cross it, and every stone carries some of that history. This chapter walks you across: window handles (`HWND`), the message procedures that receive every click and keystroke, the `WM_COMMAND` and `WM_NOTIFY` messages controls send their parents, and the careful steps Rust takes when it calls Microsoft's C functions.

Open any Native GUI example on Windows and point a tool like Spy++ or Accessibility
Insights at it. Every button you see is a real Windows button, the same kind
Notepad uses. The text inside it is drawn by Windows itself. The menus are real
Windows menus. Screen readers learn each control's name and role through Windows'
standard accessibility interface (`IAccessible`).
That is what "native controls" means in this book, and the Win32 lane is where you
can see it most plainly.

It is also the lane with the most plumbing between your app and those real
controls. Windows was designed long before Rust, and it talks to programs in its
own way. This chapter shows that plumbing piece by piece. Read it before you debug
anything that only goes wrong on Windows.

**In this chapter:**

- A short phrasebook for Windows terms you will meet on every page.
- How one Rust struct manages every window without global variables.
- How clicks and edits travel from a Windows control back to your app.
- How the backend watches a control without replacing its normal behavior.
- How painting, accessibility, focus, typing in other languages (IME), the
  clipboard, and tooltips map onto Windows.
- A checklist for when something looks wrong.

## A Windows phrasebook

You need five words to read the rest of this chapter.

- **`HWND` (window handle).** On Windows, almost everything on screen is a
  "window": the main frame, but also every button, text box, and list. Windows
  gives each one a number called a handle, and you refer to the control by that
  number.
- **Message.** Windows does not call your code directly when the user clicks.
  It puts a *message* in a queue, such as `WM_LBUTTONDOWN` ("left mouse button
  pressed") or `WM_COMMAND` ("a control has something to report"). The `WM_`
  prefix just means "window message".
- **Window procedure (`WndProc`).** The function that receives a window's
  messages. Every kind of window, called a **window class**, has one. The system's
  `BUTTON` class has Microsoft's procedure; windows the backend registers itself
  have the backend's procedure.
- **Subclassing.** Swapping in your own procedure in front of a control's
  original one so you can *notice* certain messages, then passing everything on
  to the original.
- **FFI (foreign function interface).** The way Rust calls functions written in
  another language, here Microsoft's C API, through the `windows-rs` crate. Those
  calls are `unsafe` in Rust's sense: the compiler cannot check them, so the
  backend keeps them small and documents why each one is correct.

## Architecture: one backend, many windows, no globals

`Win32Backend` owns everything in one struct:

- a `HashMap<WidgetId, NativeWidget>` mapping ids to `HWND` + `WidgetKind`;
- parent/child ordering (for layout and destruction cascades);
- per-kind state maps (values, ranges, selections, backgrounds, tooltips, scenes);
- menu state and canvas scenes.

The crucial constraint: **Win32 callbacks are static functions without a `self`.**
A window procedure cannot borrow the backend. The lane's solution is a pattern you
should understand before touching the file:

1. Window classes created by the backend carry the backend pointer in
   `GWLP_USERDATA` (or equivalent per-class plumbing) so *owned* windows can reach
   it.
2. **Standard controls keep their system procedures.** A `BUTTON` is a `BUTTON`;
   overriding its procedure would replace exactly the OS behavior the library exists
   to preserve.
3. Because controls don't run the backend's proc, their notifications travel to the
   parent as `WM_COMMAND`, where the backend *can* see them — the bridging pattern
   below.
4. For the few cases where a standard control must be observed (Enter-to-submit
   `EDIT`s, accessibility on every control, focus transitions), the backend
   **subclasses** narrowly and chains to the original procedure.

## Window classes

The backend registers one custom class per instance. Members of it:

- **`Window`, `Container`, `SplitPane`, `Canvas`** — custom windows with custom
  procedures. Containers need real window behavior for layout and background
  painting; canvases need `WM_PAINT`, `WM_MOUSEMOVE`, capture, and key handling.
- **Standard controls** — `BUTTON`, `EDIT`, `STATIC`, `LISTBOX`, `COMBOBOX`,
  `msctls_progress32`, and friends, kept exactly as the system made them.
- **`NativeGuiDataGrid`** — a dedicated class for the data grid, whose custom painting,
  in-place editors, and hit-testing justify the bespoke procedure.

Labels remain `STATIC` controls. `LabelWrap::None` keeps the control to one
automatic line while respecting authored line breaks; the other modes use
measured GDI widths to insert word- or character-boundary line breaks. To avoid
single-line truncation on multiline text with explicit newlines, the backend
omits `SS_ENDELLIPSIS` and measures each line's bounding box independently to
calculate total vertical extent (`B-1308`). The backend retains each label's
original text and recomputes the rendered breaks when text, width, or wrap mode
changes, so generated CRLFs never become part of the next layout input.

The window class name for app windows created through `app::run` is
`NativeGuiRsApp` — deliberately stable, because platform tooling (this repository's
screenshot capture) discovers app windows by class name.

## Visual styles are a manifest contract

Standard controls only look like modern Windows when the process declares a
Common-Controls v6 dependency in its application manifest. Without it the same
`BUTTON` and `LISTBOX` render in the pre-XP style — boxy borders, MS Sans Serif
glyph fallback — and classes such as `SysLink` are not registered at all.
The repository's `build.rs` embeds that dependency (plus `supportedOS` entries and
the `asInvoker` execution level that keeps UAC installer detection away from
examples such as `gui_event_dispatch`) into every example, bench, and bin it links
on MSVC targets, so the example lane is visual-style-correct by construction
(`B-482`). Embedding the library in your own application means adding the same
manifest yourself: visual styles are an activation-context contract, not something
a library can switch on at runtime.

## Auto-layout: flow children stop at anchored children

The Win32 lane lays out each container itself (`layout_plan`), and two kinds of
child meet there. *Flow* children are the auto-stacked ones: each is placed one
`AUTO_LAYOUT_GAP` after the previous flow child and fills the cross axis.
*Anchored* children carry an explicit position — either set with `set_position` or
derived by `Ui::compute_layout` from the layout engine's non-zero locations — and keep it.

The rule that keeps the two apart: a flow child is bounded by the next anchored
sibling and shrinks to end where that sibling begins (`B-482`). Without it, a
`SplitPane` sized for an earlier column height could paint straight over
a pinned progress/status row. Flexible growth obeys the same boundary — the pane
never inflates into an anchored sibling's space — and an auto-sized anchored child
is still clamped to its parent's box, so a pinned widget without an explicit size
cannot spill into a neighbouring pane. Furthermore, whenever a
`SplitPane` is laid out or resized, the Win32 backend calculates pane extents
and emits `UiEvent::SplitPaneMoved { widget_id, position, extent }` (`B-1318`),
delivering continuous divider tracking parity with GTK4 and Cocoa.

| Windows · Win32 |
|:---:|
| [![Win32 GroupBox framing a checkbox child control](../../docs/screenshots/windows/widgets/gui_widget_group_box.png)](../../docs/screenshots/windows/widgets/gui_widget_group_box.png)<br><sub>Win32 BUTTON Class Frame</sub> |

*Figure 19.1: A BUTTON-class GroupBox kept exactly as the system made it, framing a child checkbox in the native system font (gui_widget_group_box).*

## The bridging pattern

Here is the single most important mechanism in the lane. Child controls send their
notifications to the parent as `WM_COMMAND` (or `WM_NOTIFY` for common controls).
The backend, in its parent procedures, **re-posts** the interesting ones as private
messages in the `0x8001`–`0x8011` range (`WM_BRIDGED_CLICK`, `WM_BRIDGED_TEXT_SUBMIT`,
`WM_BRIDGED_DROP`, `WM_BRIDGED_GRID_SELECT`, …). A single mapping function —
`map_message_to_event` — then translates *both* the bridged messages and the direct
ones into `UiEvent`s uniformly.

Why the detour? Because a bridged message arrives with a consistent shape
(`wparam`/`lparam` carrying ids and payload indices) at a single choke point, so
event translation lives in one function instead of being scattered across dozens of
subclassed procedures. Event constructs that predate the bridge — like
Enter-to-submit on `EDIT`, which has no notification — are subclassed only to
*produce* a bridged message:

- `SetWindowLongPtrW(GWLP_WNDPROC)` installs the subclass,
- the subclass procedure posts `WM_BRIDGED_TEXT_SUBMIT` via `SetPropW`-carried
  state,
- everything else keeps flowing through the same mapping function.

There is also `WM_TASK_WAKE` (`0x800D`), the `UiProxy` wake hook: worker threads post
it with `PostThreadMessageW` (creating the thread's message queue if needed, so a
fresh worker never drops its first wake), and the blocked `GetMessageW` returns,
letting the queue drain (Chapter 15).

```mermaid
sequenceDiagram
    participant CHILD as Child Control<br/>(BUTTON / EDIT HWND)
    participant PARENT as Parent Window<br/>Procedure (WNDPROC)
    participant BRIDGE as Message Bridger<br/>(0x8001..0x8011)
    participant DISPATCH as map_message_<br/>to_event
    participant QUEUE as Ui Event Queue

    CHILD->>PARENT: WM_COMMAND / WM_NOTIFY (BN_CLICKED / EN_CHANGE)
    PARENT->>BRIDGE: PostMessageW(WM_BRIDGED_CLICK, widget_id, 0)
    Note over PARENT,BRIDGE: Decouples OS callback<br/>from active Ui borrow
    
    BRIDGE->>DISPATCH: Window message loop receives 0x8001..0x8011
    DISPATCH->>QUEUE: UiEvent::Clicked(widget_id)
```
*Figure 19.2: The Win32 Bridging Pattern: re-posting raw child HWND notifications as private bridged messages (`0x8001`..`0x8011`) for uniform, re-entrancy-free event mapping.*

## Window properties: crossing the static-procedure boundary

The Win32 source now requires explicit unsafe scopes inside unsafe functions
and adjacent operation-specific `// SAFETY:` rationales (B-717). The shared
checker accepts `--backend win32` and, with no `--backend` argument, scans every
native backend (Cocoa, GTK, Win32) so one CI step covers all three. The
annotation audit covers 686 blocks; a strict Windows cross-target compile
reports no unsafe-operation diagnostics. These are review aids, not proof of
soundness: native lifetime, callback and thread behavior still need Windows
runtime evidence.

Static procedures cannot read the backend struct, so state that a procedure needs
travels as **window properties** (`SetPropW`/`GetPropW`), per widget, with cleanup
on destroy:

| Property | Carries | Read by |
|---|---|---|
| `NATIVE_GUI_BG_BRUSH` | `HBRUSH` for the widget's background | `WM_CTLCOLOR*` handlers in parent procs |
| `NATIVE_GUI_CONTEXT_MENU` | the attached context-menu `HMENU` | `WM_CONTEXTMENU` handling |
| `NATIVE_GUI_CANVAS_SCENE` | an owned scene box | `WM_PAINT` canvas replay |
| `NATIVE_GUI_A11Y` | an accessibility snapshot | `WM_GETOBJECT` answers |

Memory rules are part of the design: a replaced property's previous value is freed
(e.g., the old brush deleted before storing a new one), and `WM_DESTROY` plus
`remove()` release everything a widget owned — including brushes for child controls
that never receive `WM_DESTROY` themselves. When you add state that a static
procedure needs, this table is the pattern: a named property, an owner, and a
release path — never a global.

## Subclassing rules

Three rules, all learned in this codebase:

1. **Always chain.** Keep the original `WNDPROC` (stored as
   `NATIVE_GUI_A11Y_ORIG_PROC` or an equivalent property) and call it via
   `CallWindowProcW` for messages you do not consume. Composed subclasses (the
   accessibility subclass is composed with the Enter-and-cursor subclasses) must
   chain through each other in order.
2. **Subclass for observation, not replacement.** The system's button behavior,
   edit semantics, listbox selection model — all preserved. Subclasses *notice*
   `WM_GETOBJECT`, `WM_SETFOCUS`, `WM_LBUTTONUP`; they do not reinvent them.
3. **Clean up on destroy.** Restore the original procedure in `WM_DESTROY`/`remove`
   paths so teardown is total.

## Painting

Three painting stories coexist:

- **Canvas scenes replay with GDI** in `paint_canvas_scene` from `WM_PAINT`
  (Chapter 14). GDI's limits are declared: scenes containing images are rejected
  with `UnsupportedWidget("canvas_image")` — a refusal, not a silent omission.
- **The DataGrid custom-paints** in `data_grid_window_proc`, including its in-place
  editors and grid selection visuals.
- **Backgrounds flow through `WM_CTLCOLOR*`.** The parent procedure answers
  `WM_CTLCOLORBTN`/`EDIT`/`LISTBOX`/`SCROLLBAR`/`STATIC`/`DLG` with the child's
  `NATIVE_GUI_BG_BRUSH`. This is the mechanism behind the platform note in Chapter 12:
  Win32 paints backgrounds via brushes, GTK via CSS, and the visual result differs
  in exactly the details each platform owns (borders, focus rings, disabled tinting).
  Common controls (`SysListView32`) also require non-client dark theming: without
  `SetWindowTheme(hwnd, "DarkMode_Explorer", NULL)` (loaded dynamically from
  `uxtheme.dll` to preserve minimal environment portability), the system paints an
  unstyled 21px bright white scrollbar trough between panes in dark mode (`B-1389`).

`draw_demo_cube` exists for the Vulkan demo path and paints on demand; real GPU work
goes through the `VulkanCanvasHandle::Win32 { hwnd, hinstance }` surface handle
(Chapter 14). CAP-026 reports `vulkan_surface` and `directx_surface` for this
host-handle integration; it does not claim a Vulkan SDK or renderer is installed.

## Accessibility

Windows accessibility here is not an afterthought — it is `IAccessible` served
through `WM_GETOBJECT`, built from a shared snapshot:

1. Every widget stores an `A11ySnapshot` (name, description, role, state) as the
   `NATIVE_GUI_A11Y` property; `set_enabled` and `set_accessible_*` update it live.
2. `WM_GETOBJECT` answers with a COM `IAccessible` object built from that snapshot
   (`#[windows::core::implement]`, the `NativeGuiAccessible_Impl` wrapper).
3. Backend-owned classes answer from their procedures; standard controls get the
   composed subclass, which serves the same snapshot.
4. The object delegates the rest to the system's standard accessible object
   (`CreateStdAccessibleObject`), so item children, values, and default actions stay
   available — and parent/sibling navigation queries the neighbouring window's own
   `WM_GETOBJECT` answer (the system proxy reports a degraded parent for child
   controls).

The pattern to notice: **the snapshot is the shared model's; the COM object is the
platform's.** Your app sets an accessible name once (`Ui::set_accessible_name`) —
portable — and each lane delivers it in the platform's own vocabulary.

Windows has two accessibility languages. The older one, MSAA, is the `IAccessible`
interface above. The newer one is **UI Automation (UIA)**, which modern screen
readers prefer. The backend-owned window classes (`Window`, `Container`,
`SplitPane`, `Canvas`, `DataGrid`) speak both: when `WM_GETOBJECT` asks for
`UiaRootObjectId`, they return a UIA provider built from the same snapshot
(`NativeGuiUiaProvider`, plus row and canvas-element providers for grids and
canvases) through `UiaReturnRawElementProvider`. Standard controls such as
`BUTTON` already ship Microsoft's own UIA providers, so the backend passes that
request through untouched. Wider UIA coverage is still on the roadmap; the book
keeps what ships and what is planned distinct (Chapter 22).

## Focus, IME, clipboard, tooltips

- **Focus (`B-224`).** `set_focusable` toggles `WS_TABSTOP`; `set_focus` calls
  `SetFocus` (hidden or disabled targets return typed errors). `WM_SETFOCUS`/
  `WM_KILLFOCUS` transitions — from owned procs and the standard-control subclass —
  are bridged into `UiEvent::FocusChanged`, keeping the shared focus record truthful.
- **IME (`CAP-002c`).** Composition text is read via `WM_IME_*` with
  `GCS_RESULTSTR` for commits; the normalized `CompositionChanged`/`Char` contract
  from Chapter 9 is implemented here (and, per platform, Win32 commits *before* the
  end marker — the ordering difference the event catalog warns about).
- **Clipboard (`B-053`).** `set_clipboard_text`/`clipboard_text` use
  `OpenClipboard`/`EmptyClipboard`/`SetClipboardData`/`GetClipboardData` with
  `CF_UNICODETEXT` and `GlobalAlloc(GMEM_MOVEABLE)`; ownership transfers on success,
  `CloseClipboard` runs on all paths. The `Win32_System_DataExchange` and
  `Win32_System_Memory` crate features carry the API surface.
- **Tooltips (`B-051`).** A per-window tooltip control (`TOOLTIPS_CLASSW`) is
  created lazily, registered with `TTM_ADDTOOLW` (`TTF_IDISHWND | TTF_SUBCLASS`),
  and updated with `TTM_SETTOOLINFOW`; `remove()` destroys it with its owner.

| Windows · Win32 |
|:---:|
| [![Native EDIT control with placeholder text on Windows](../../docs/screenshots/windows/widgets/gui_widget_text_input.png)](../../docs/screenshots/windows/widgets/gui_widget_text_input.png)<br><sub>Win32 EDIT Control</sub> |

*Figure 19.3: A native EDIT control with placeholder text on Windows — the surface the IME, Enter-to-submit, and clipboard paths above act on (gui_widget_text_input).*

## The debugging checklist

When something misbehaves only on Windows, work this list in order:

1. **Is the event missing, or the bridge?** Run with the bridged message range in a
   debugger or captured log. Missing `WM_BRIDGED_*` means the subclass or parent
   `WM_COMMAND` path; a bridged message that maps to no `UiEvent` means
   `map_message_to_event`.
2. **Check the property, not the struct.** Background, context menu, scene, and
   accessibility state live in window properties; a stale or freed property is the
   usual culprit for "painted once, blank later."
3. **Verify the guard.** `UnsupportedWidget`/`UnsupportedCapability` errors are
   answers, not failures — print them before assuming a bug.
4. **Suspect the subclass chain.** Composed subclasses are the most fragile
   machinery in the lane; if the original proc isn't chained, everything *else*
   breaks in ways that look unrelated.
5. **Measure with real DPI and real focus.** Scale factors and focus transitions
   under a real shell surface bugs that Mock and headless tests structurally cannot.

## Edge behaviors worth knowing

Small behaviors that surprise people integrating the lane, each verified in the
implementation:

| Situation | What the lane does | Why (and what to design) |
|---|---|---|
| Focus a hidden or disabled widget | Typed error from `set_focus` | Visibility/enablement are prerequisites; check state before focusing |
| Disabled control clicked | No event reaches the app | The OS eats input on disabled controls — disable is not just visual |
| Canvas scene containing an image | `UnsupportedWidget("canvas_image")` | GDI limitation, declared not hidden (Chapter 14) |
| Create a Calendar | `UnsupportedWidget("calendar")` | Explicit refusal restores cross-target compilation (B-743); native Calendar parity remains B-723 |
| Tooltip after `remove` | Tooltip control destroyed with the owner | Per-widget tooltip controls are owned children |
| Background on a standard control | Parent answers `WM_CTLCOLOR*` with the child's brush | Child controls with their own painting (e.g. lists) tint only partially |
| Context menu on any widget | `NATIVE_GUI_CONTEXT_MENU` property + `TrackPopupMenuW` | The menu fires through the same `MenuItemSelected` path as the menu bar |
| Combo box items updated dynamically | `CB_RESETCONTENT` + `CB_ADDSTRING` + `CB_SETCURSEL` | Replaces items in place without tearing down the native window (`B-1389`) |
| Combo box with an attached list | List stays expanded (documented quirk) | Deliberate note in the source; avoid pop-out styles when in doubt |
| Multiline `EDIT` text | CRLF line breaks in the control | Conversion happens at the seam; the shared model sees `\n` |
| `Ctrl+C`/`Delete`/... with a focused `EDIT` | The stroke stays with the control; no registered accelerator fires | The control already processed the key natively, so the pump exempts the editing class (`is_text_editing_stroke`, FS-312) — mimicking GTK, where the widget claims those keys first (Chapter 9) |

The last two rows are the kind of documentation this lane keeps in its source
comments — if you port or extend Win32 widgets, keep the same habit: **every
platform quirk that could cost a future maintainer an afternoon gets a comment at
the site and, if user-visible, a note in `docs/reference/widget-reference.md`.**

| Windows · Win32 |
|:---:|
| [![COMBOBOX control with its drop-down arrow on Windows](../../docs/screenshots/windows/widgets/gui_widget_combo_box.png)](../../docs/screenshots/windows/widgets/gui_widget_combo_box.png)<br><sub>Win32 COMBOBOX Control</sub> |

*Figure 19.4: A native COMBOBOX control with its drop-down arrow; the attached-list quirk in the table above is documented lane behavior, not a missing feature (gui_widget_combo_box).*

## Summary

- One backend struct owns all the state. Window procedures have no `self`, so
  they find the backend through window properties, and standard controls such as
  `BUTTON` keep Microsoft's own procedures.
- Controls report to their parent window. The backend re-posts the reports it
  cares about as private `WM_BRIDGED_*` messages, and one function,
  `map_message_to_event`, turns them into `UiEvent`s. `WM_TASK_WAKE` wakes the loop
  when a worker thread posts.
- When the backend subclasses a control, it only watches. It always passes
  messages on to the original procedure and puts the original back on teardown.
- Painting comes in three flavors: canvas scenes replayed with GDI (images are
  refused there), a custom-painted DataGrid, and background brushes for everything
  else.
- Screen readers get a shared snapshot of names and roles through `WM_GETOBJECT`,
  as MSAA (`IAccessible`) and, for backend-owned windows, as a UI Automation
  provider; everything else falls back to Windows' standard objects.
- Focus, IME, clipboard, and tooltips use the normal Windows features for each,
  following the same rules you learned in Parts I and II.

## Try it

1. In `crates/native-gui-win32/src/lib.rs`, find `map_message_to_event` and list the
   `WM_BRIDGED_*` constants with the `UiEvent` each becomes.
2. Trace `set_background_color` to its `WM_CTLCOLOR*` consumer and identify the
   release path for the old brush.
3. Run `cargo check --features windows-backend --lib` and find which warnings are
   platform-conditioned — then read the CI job for the Windows lane
   (`.github/workflows/ci.yml`) to see what gets compiled and tested beyond your
   host.

*Sources:* `crates/native-gui-win32/src/lib.rs`, `docs/guides/backend-development.md`,
`scripts/capture_windows_screenshots.ps1`, `.github/workflows/ci.yml`.

**Next:** [Chapter 20 — GTK4: Real Controls on Linux](ch-20-gtk-backend.md) →
