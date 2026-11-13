# Chapter 11 — Dialogs, Pickers, and Modals

![Chapter 11 Illustration](../media/ch11-1792461381081-113b4a0a.jpg)

> **The Threshold of Shadows**  
> *Before passing through the stone archway into the starlit night, a traveler in a wide-brimmed hat halts on the threshold, pocket watch dangling from gloved fingers under the carriage lamp. Time stands suspended while the open ledger on the flagstones displays a constellation map stamped with an urgent red seal, demanding confirmation before the journey can proceed.*
>
> **The Engineering Reality**  
> A dialog is a threshold: the app stops and asks before the journey goes on. This chapter covers the native ways your app can ask — file choosers, alerts, yes/no confirmations, colour and font pickers, and the guard that catches a close while work is unsaved. The trick throughout is that your code never waits at the door: the question goes out, and the answer comes back later as an ordinary event.

Dialogs are where your application talks *back*: asking for a file, confirming a
destructive action, warning about unsaved work, protecting an in-progress close. They
are also where cross-platform applications most often degrade into inconsistency,
because every platform has its own dialog idioms. This chapter covers the library's
dialog model — widget-based dialogs, programmatic confirm dialogs, and close
interception — and the patterns that keep flows coherent across lanes.

**In this chapter:**

- `FileChooserDialog`: open and folder modes, selection events, reusing one widget.
- `AlertDialog` and alert severity levels.
- Programmatic confirm dialogs: tokens, `DialogResponse`, and multi-dialog flows.
- Prompt dialogs with `TextInput` in a dedicated window.
- The colour/font picker foundation: `Rgba`, descriptors, and preferences.
- Close interception: the unsaved-changes pattern.
- Where native modal behavior differs per lane.

## `FileChooserDialog`

| Windows · Win32 | macOS · Cocoa | Linux · GTK4 |
|:---:|:---:|:---:|
| [![Native file chooser on Windows Win32](../../docs/screenshots/windows/widgets/gui_widget_file_chooser_dialog.png)](../../docs/screenshots/windows/widgets/gui_widget_file_chooser_dialog.png)<br><sub>Win32 Native</sub> | [![Native file chooser on macOS Cocoa](../../docs/screenshots/macos/widgets/gui_widget_file_chooser_dialog.png)](../../docs/screenshots/macos/widgets/gui_widget_file_chooser_dialog.png)<br><sub>Cocoa AppKit</sub> | [![Native file chooser on Linux GTK4](../../docs/screenshots/linux/widgets/gui_widget_file_chooser_dialog.png)](../../docs/screenshots/linux/widgets/gui_widget_file_chooser_dialog.png)<br><sub>GTK4 Adwaita</sub> |

*Figure 11.1: The FileChooserDialog control across Windows Win32, macOS Cocoa, and Linux GTK4 before opening the platform picker (gui_widget_file_chooser_dialog).* 

The file chooser is a **widget**: you create it, place it in your layout like any
other control (usually a toolbar button), and the platform presents the native
picker when it is activated.

```rust
let open_chooser = ui.create(WidgetKind::FileChooserDialog, Some("Open File..."))?;
ui.set_size(open_chooser, 120, 32)?;
ui.attach(toolbar, open_chooser)?;
```

Selection arrives through the selection event family:

```rust
UiEvent::SelectionChanged { widget_id, selected: Some(path), index: None }  // picked
UiEvent::SelectionChanged { widget_id, selected: None, index: None }       // cancelled
```

Three practical notes:

- **The widget's label is the button label** (`set_text` changes it) — the notepad
  uses two choosers, "Open File..." and "Save As...", for its two flows. The dialog
  itself is platform-native: GTK's file chooser, Win32's common dialog, by way of the
  backend.
- **A cancelled selection is a real event** with `selected: None`. Handle it — the
  most common bug in first applications is treating "cancel" as "nothing happened"
  and then acting on stale state.
- **Deferred action applies.** Selection handling belongs in the translate-then-act
  pattern (Chapter 6): record the path, apply it after the pass.

MarkPad keeps its open-file chooser hidden and calls `Ui::activate` on it from
File → Open, the toolbar's Open tool, and Ctrl+O. The chooser still uses the native
picker; an accepted path loads through `Document::open`, while cancellation leaves
the current document unchanged. See `apps/native-gui-examples/examples/common/markdown_editor.rs`
for the shared app flow.

### Folder picks

Some flows want a directory, not a file. `Ui::set_file_chooser_mode(id,
FileChooserMode::PickFolder)` switches the chooser to folder selection. The
capability is guarded: a lane that cannot present a folder picker returns
`UnsupportedCapability("file_chooser_pick_folder")` rather than silently showing the
wrong dialog — a contract the trait's default implementation exists to enforce.

## `AlertDialog` and severity

`AlertDialog` is the widget form of a native message dialog: place a button labeled
"About" (or whatever), and when it is clicked the platform shows the alert. Severity
is part of the shared model:

```rust
let about = ui.create(WidgetKind::AlertDialog, Some("About this app"))?;
ui.set_alert_level(about, AlertLevel::Info)?;    // Info | Warning | Error
```

Win32, GTK, and Cocoa map the levels to system message types/icons (such as
`NSAlertStyle` on macOS), so a `Warning` alert
wears the platform's warning dress — the alert looks like the OS's alert because it
is one. Alert dialogs are fire-and-forget by design (there is no response event);
the moment you need an *answer*, you want the confirm flow below.

| Windows · Win32 | macOS · Cocoa | Linux · GTK4 |
|:---:|:---:|:---:|
| [![Native message dialog on Windows Win32](../../docs/screenshots/windows/widgets/gui_widget_alert_dialog.png)](../../docs/screenshots/windows/widgets/gui_widget_alert_dialog.png)<br><sub>Win32 Native</sub> | [![Native message dialog on macOS Cocoa](../../docs/screenshots/macos/widgets/gui_widget_alert_dialog.png)](../../docs/screenshots/macos/widgets/gui_widget_alert_dialog.png)<br><sub>Cocoa AppKit</sub> | [![Native message dialog on Linux GTK4](../../docs/screenshots/linux/widgets/gui_widget_alert_dialog.png)](../../docs/screenshots/linux/widgets/gui_widget_alert_dialog.png)<br><sub>GTK4 Adwaita</sub> |

*Figure 11.2: Alert dialog launcher interface showing trigger buttons prior to modal display across Windows Win32, macOS Cocoa, and Linux GTK4 (gui_widget_alert_dialog).*

> **Honesty.** Because `AlertDialog` has no response channel, anything requiring a
> Yes/No or OK/Cancel decision uses `show_confirm_dialog` (with its
> `DialogResponse` event) or a prompt window (below). The library documents this
> split deliberately rather than pretending one control does both.

## Programmatic confirm dialogs

`Ui::show_confirm_dialog(title, message) -> GuiResult<u64>` is the answer-path
dialog. It takes no widget id because it is not a widget: the app asks, the platform
asks the user, and the answer returns as an event.

```rust
let token = ui.show_confirm_dialog(
    "Delete file?",
    "This will move report.txt to the trash.",
)?;
// ... later events ...
UiEvent::DialogResponse { token, confirmed: true } => { /* proceed */ }
```

Contract details that matter in real applications:

- **The return value is a token**, monotonically allocated by `Ui`. Multiple dialogs
  may be in flight; `DialogResponse` carries the token so you can pair answers to
  requests. Store the token with whatever action it guards.
- **The dialog is modal to the platform**: GTK builds a `gtk::AlertDialog`
  (`Yes`/`No` buttons, Yes first) parented to the first window, whose `choose`
  callback pushes the event; Win32 shows a blocking
  `MessageBoxW(MB_YESNO | MB_ICONQUESTION)` and queues the bridged answer; Cocoa
  runs an `NSAlert` modally (`runModal`) and queues its answer the same way. Same
  contract, platform-native mechanics (and, on Windows, the answer arrives via the
  same queued-event path every other event uses, so your single loop stays the only
  place events are consumed).
- **Do not block on the answer.** The call *returns immediately* on lanes where the
  dialog is asynchronous — the response is an event like any other. Code that treats
  the return value as "the answer" is broken by construction.

The file manager's delete flow is the canonical example: confirm → run the trash
operation → on `TrashFailed`, show a *second* confirm ("permanently delete?") →
proceed or cancel. Two tokens, one action, no modal call stacks.

```mermaid
stateDiagram-v2
    [*] --> Idle : Application Running
    Idle --> ModalActive : Ui&#58;&#58;show_confirm_dialog(title, msg)
    note right of ModalActive
        Monotonic Token allocated
        OS Modal or Sheet presented
        Parent window interaction locked
    end note

    ModalActive --> EventQueued: User selects Yes or OK
    ModalActive --> EventQueued: User selects No or Cancel
    note right of EventQueued
        UiEvent::DialogResponse(token, confirmed)
        pushed to Ui queue
    end note

    EventQueued --> Idle : Ui&#58;&#58;dispatch_events drains response
```
*Figure 11.3: Programmatic Confirm Dialog Lifecycle: token-associated request dispatch, OS modal suspension, and asynchronous event response pairing.*

## Prompt dialogs

For text input beyond a confirm — new folder name, rename, search query — the
repository's examples use a small pattern rather than a dedicated prompt API: a
**create-once dialog window** holding a `TextInput` (and OK/Cancel buttons), shown
and hidden rather than created and destroyed per use.

```rust
// Build once:
let prompt = ui.create(WidgetKind::Window, Some("Rename"))?;
let input = ui.create(WidgetKind::TextInput, None)?;
let ok = ui.create(WidgetKind::Button, Some("OK"))?;
ui.attach(prompt, input)?; ui.attach(prompt, ok)?;
ui.hide(prompt)?;

// Use many times: show, seed, wait for TextSubmitted/Clicked, hide.
```

Why a window and not an `AlertDialog`? Because you need the value back, you want to
control buttons and validation, and — on some lanes — a top-level dialog window is
exactly how the OS expects an input prompt to be presented. The file manager's
`file_manager_ops.rs` helper wraps this pattern (places list, row formatting, prompt
builder, progress math) so several flows share it; Chapter 29 reuses it directly. A
create-once prompt also avoids a real regression class: creating and destroying
top-level windows per keystroke is a leak-shaped habit on lanes where window teardown
is not synchronous (the helper's comment in this repository says exactly that:
"create-once, show/hide lifecycle because GTK `remove` does not destroy top-level
windows").

The File Manager uses the same window for prompt, confirm, and message modes, but
the content changes between presentations. Its shared helper wraps long and
multiline messages into separate labels, reserves the lower row for distinct action
buttons, computes the root layout, then reapplies explicit geometry to the message
lines and controls before showing the window. It registers the dialog as an
additional layout root and reflows its current content after a `WindowResized`
event; this is useful when a secondary window must resize without replacing the
main window's layout root. Prompt focus remains in the input; confirm and message
focus remains on OK. The shell retains Enter submission, Escape cancellation, and
the existing Cancel action. See the concrete flow in
[Chapter 29](../part-5-case-studies/ch-29-file-manager.md).

> **Honesty.** The dialog geometry and message-wrapping regressions run on Mock;
> the Cocoa-feature test and example-build lanes pass, but those checks do not
> establish live AppKit text bounds or an interactive, window-scoped capture. Keep
> those native visual checks distinct from headless geometry evidence (B-646).

## Color and font pickers: the shared foundation

The colour picker (`ColorDialog`) and font picker (`FontDialog`) families started on
the roadmap (`docs/roadmaps/widget-expansion-roadmap.md` sections 12–14). Their
*data* layer landed first, in `crates/native-gui-core/src/pickers.rs`, because
preferences must validate and round-trip identically on every lane no matter which
native dialog eventually presents them:

- `Rgba` — the additive alpha-bearing colour. `Rgba::from(color)` is opaque
  (`a = 255`), and `Color::from(rgba)` drops alpha, so the loss stays visible at the
  call site.
- `FontDescriptor` (`family`, `size_pt`, `weight`, `italic`) with `FontWeight` steps
  from `Thin` to `Black`, plus `FontEffects` (`underline`, `strikeout`, `color`).
- `ColorDialogData` — initial colour, the custom palette (capped at
  `MAX_CUSTOM_COLORS = 16`), and the full-mode/alpha flags; `remember_accepted`
  refreshes the initial colour so reopening starts where the user finished.
- `FontDialogData` — initial descriptor, effects, and the size-range restriction,
  including the shared `clamp_size` rule that keeps a native answer inside the
  configured range even where the platform dialog cannot restrict itself. Validation
  is typed (`PickerError`, `PickerResult`), and every type is serde-serializable, so
  an application can persist its dialog preferences without backend help.

```rust
let mut data = ColorDialogData::new(Rgba::from(Color::rgb(28, 105, 190)));
data.push_custom(Rgba::new(255, 255, 255, 255))?;  // 17th entry: TooManyCustomColors
let json = serde_json::to_string(&data)?;           // app-owned preference file
```

`ColorDialog` itself is a widget now (NPC-003): create it, seed the preferences, and
handle the two-event answer.

```rust
let dialog = ui.create(WidgetKind::ColorDialog, Some("Pick colour…"))?;
ui.set_color_dialog_data(dialog, data)?;

// ... events, after activation lifts the native chooser ...
UiEvent::ColorChanged { color, .. } => { candidate = Some(color); }   // live preview
UiEvent::ColorSelected { color: Some(color), .. } => { doc.color = color; }
UiEvent::ColorSelected { color: None, .. } => { candidate = None; }   // cancelled
```

Three contract details are the ones applications get wrong:

- **Exactly one `ColorSelected` per activation**, with `None` meaning cancelled —
  the same "cancel is a real event" discipline as the file chooser.
- **`ColorChanged` is a preview, not a commit.** It arrives while the dialog is
  still open, and only on lanes whose native chooser supports live preview (the
  capability is reported per lane, like every other optional behaviour in this
  book). If your application renders the candidate, it must be able to restore the
  previous state — the cancel case is the trap.
- **Accept updates the stored `initial` colour** through the shared model, so the
  next open starts where the user finished, while the palette stays
  application-owned and serializable.

> **Honesty.** The shared model, the widget, its events, and the deterministic Mock
> behaviour are landed (`MockBackend::inject_color_dialog_result` scripts accept or
> cancel headlessly, and an activation with no fixture cancels). Cocoa maps the kind
> to a push button that opens the shared `NSColorPanel`. It emits live `ColorChanged`
> and exactly one `ColorSelected` when the panel closes (B-691), and the
> `gui_widget_color_dialog` example pair exercises it (B-718). Since B-1450, GTK
> (`gtk::ColorDialog`) and Win32 (`ChooseColorW`) open their native choosers too.
> Those two are modal and report only the final `ColorSelected`; they send no live
> `ColorChanged` previews, so do not build a feature that depends on previews there.

`FontDialog` mirrors that shape: `set_font_dialog_data` seeds the descriptor,
effects, and size range; `FontChanged` previews; `FontSelected` answers with
`Some((FontDescriptor, FontEffects))` or `None`; and `HelpRequested` fires on lanes
that offer a help affordance. One extra shared rule applies — the chosen point size
is clamped to the configured `min_size_pt`/`max_size_pt` range where the answer is
produced and again when the accepted value is stored, so a lane whose native dialog
cannot restrict itself still returns a portable result. Cocoa opens the shared
`NSFontPanel` from a push button (B-691; example `gui_widget_font_dialog`). GTK
(`gtk::FontDialog`) and Win32 (`ChooseFontW`) open their native font choosers
(B-1450) and, like their colour dialogs, answer with `FontSelected` only.

## Close interception: protecting unsaved work

The lifecycle chapter mentioned it; here is the full pattern. By default, an OS close
request tears the window down. Guard it:

```rust
ui.set_close_guard(window, true)?;
// ...
UiEvent::CloseRequested { widget_id } => {
    if doc.is_dirty() {
        let token = ui.show_confirm_dialog("Discard changes?", "…")?;
        // remember: on DialogResponse { token, confirmed: true } → approve close
    } else {
        approve_close_now(window);
    }
}
```

While guarded, an OS close request (the X button, Alt+F4, the system menu) becomes a
`CloseRequested` event and **the window stays open** until your application approves
the close — typically by lifting the guard and removing the window. The capability
follows the same rule: `set_close_guard` defaults to `UnsupportedCapability` on
lanes without interception, so a guard you rely on cannot silently fail.

GTK4, Win32, and Cocoa implement the shared guard. GTK stops the native
`close-request` signal while guarded; Win32 intercepts `WM_CLOSE`; Cocoa's
`windowShouldClose:` delegate returns `NO`. Mock tests the same event/token
workflow. Type-checks and bridge tests do not replace a live host check of the
native close button or keyboard shortcut.

Approve-close mechanics: the guarded window remains under the platform's ownership
until you lift the guard (`set_close_guard(window, false)`) and then close the window
through the normal path (removing it, or letting the platform close now proceed).
Keep the approval in one helper function so "close when clean", "close after confirm",
and "close from the menu" cannot diverge — the same single-exit-path discipline as
Chapter 6.

## Multi-page flows: a wizard without a Wizard widget

The setup-wizard example pair (`gui_wizard` + `mock_wizard`) answers a question this
chapter keeps circling: how do you build a multi-step flow when the library has no
step control? You compose it. The entire flow — pages, per-page validation,
conditional routing, Back/Next/Cancel, and the review gate — lives in a pure-Rust
state machine (`apps/native-gui-examples/examples/common/wizard_core.rs`), and the native window is one
container per page switched with `show`/`hide`, ordinary inputs, and three buttons.

Three properties fall out of that split, and they are the reason to copy it:

- **Blocked navigation is testable.** Next on an incomplete page returns a typed
  `Blocked { page, reason }` and changes nothing; the headless walkthrough asserts
  every route and every validation boundary.
- **Routing is data.** A free plan skips the billing page, and Back mirrors the same
  rule — one forward/backward target pair instead of two hand-built UI flows.
- **The final commit is explicit.** The review page finishes only when the terms are
  accepted, and the summary masks sensitive input (the card number shows its last
  four digits).

> **Platform note.** Because the flow is composition, it needs no new widget kind and
> no per-lane code: the same core drives the native window and the headless
> walkthrough. Text edits drive validation and refresh the Next button as you type;
> Cocoa reports those edits through a retained `NSTextField` delegate, whether or
> not you enable completion suggestions. Widget positions and sizes remain hints
> the lane may interpret slightly differently.

## How modal behavior differs per lane

Modal dialogs are one of the areas where "native" genuinely means "different in
detail". What the shared model guarantees is the *event shape*; what it does not
promise is pixel-identical presentation:

> **Platform note.** GTK's confirm dialog is a window-modal `gtk::AlertDialog` parented
> to the first window — it blocks interaction with that window, not your process.
> Win32's `MessageBoxW` is application-modal and blocking *inside the backend call*,
> with the answer bridged back as a queued event, and Cocoa's `NSAlert` `runModal`
> works the same way: on those two lanes the call returns once the user has answered,
> but the answer still reaches you only as an event. All three deliver
> `DialogResponse`; none promises
> identical visuals, button order, or default focus. If a flow depends on the
> dialog's *look*, that flow is not portable — put the decision in your testable
> core instead.

That last sentence is the chapter's core lesson, and it is the pattern every case
study in Part V follows: **the decision logic lives in the core; the dialog is
presentation.** `mock_file_manager` tests the delete-confirm-overwrite sequence
without ever showing a dialog, because the flow is expressed as core operations plus
tokens, not as dialog choreography.

## Summary

- `FileChooserDialog` is a widget: label it, attach it, handle
  `SelectionChanged { selected }` including the `None` (cancel) case; folder mode
  via `set_file_chooser_mode` (capability-guarded).
- `AlertDialog` is the fire-and-forget native alert with `AlertLevel`
  (`Info`/`Warning`/`Error`) mapped to native severity.
- Answers come from `show_confirm_dialog` + `DialogResponse { token, confirmed }`;
  tokens match answers to requests; never treat the call itself as the answer
  (it returns at once on GTK, after the user answers on Win32 and Cocoa).
- Prompts use a create-once window with `TextInput` + buttons; show/hide, don't
  create/destroy per use.
- The `ColorDialog`/`FontDialog` data foundation (`crates/native-gui-core/src/pickers.rs`) round-trips and
  validates preferences (`Rgba`, `FontDescriptor`, `FontEffects`, the 16-entry
  palette cap, the shared size clamp); both widgets also ship with the
  preview/accept/cancel event contract and a deterministic Mock. Cocoa, GTK, and
  Win32 open native choosers; only Cocoa sends live previews.
- Close interception (`set_close_guard` → `CloseRequested` → approve) makes
  unsaved-work protection reliable and capability-checked.
- Modal presentation differs per lane; decision logic belongs in the testable core,
  dialogs are presentation.

## Try it

1. Add unsaved-change protection to your Chapter 3 counter: mark dirty on increment,
   read increment on exit (`finish`), confirm intercept on a `set_close_guard`
   window. Test the confirm path on Mock by pushing a synthetic `DialogResponse`.
2. Build a create-once prompt window for renaming a label, then drive it three times
   in a Mock walkthrough and assert the label's final text. Note that the walkthrough
   never shows a native window.
3. Find `TrashFailed` handling in `apps/native-gui-examples/examples/common/file_manager_ops.rs` (used by
   `gui_file_manager.rs`) and describe in one sentence how the two-confirm sequence
   maps onto the token mechanism.

*Sources:* `crates/native-gui-core/src/ui.rs` (`show_confirm_dialog`, close guard, choosers, alerts),
`crates/native-gui-core/src/events.rs` (`DialogResponse`, `CloseRequested`), `apps/native-gui-examples/examples/gui_widget_file_chooser_dialog.rs`,
`apps/native-gui-examples/examples/gui_widget_alert_dialog.rs`, `apps/native-gui-examples/examples/common/file_manager_ops.rs`,
`apps/native-gui-examples/examples/common/markdown_editor.rs`,
`apps/native-gui-examples/tests/showcase_editor_tours.rs`, `docs/reference/widget-reference.md`.

**Next:** [Chapter 12 — Themes, Styling, and Stock Art](ch-12-themes-styling-artprov.md) →
