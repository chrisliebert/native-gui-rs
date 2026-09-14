# Chapter 11 — Dialogs, Pickers, and Modals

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
- Close interception: the unsaved-changes pattern.
- Where native modal behavior differs per lane.

## `FileChooserDialog`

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

GTK and Win32 map the levels to system message types/icons, so a `Warning` alert
wears the platform's warning dress — the alert looks like the OS's alert because it
is one. Alert dialogs are fire-and-forget by design (there is no response event);
the moment you need an *answer*, you want the confirm flow below.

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
- **The dialog is modal to the platform**: GTK builds a `gtk::MessageDialog`
  (`ButtonsType::YesNo`, `MessageType::Question`) transient for the first window,
  whose response handler pushes the event; Win32 shows a blocking
  `MessageBoxW(MB_YESNO | MB_ICONQUESTION)` and queues the bridged answer. Same
  contract, platform-native mechanics (and, on Windows, the answer arrives via the
  same queued-event path every other event uses, so your single loop stays the only
  place events are consumed).
- **Do not block on the answer.** The call *returns immediately* on lanes where the
  dialog is asynchronous — the response is an event like any other. Code that treats
  the return value as "the answer" is broken by construction.

The file manager's delete flow is the canonical example: confirm → run the trash
operation → on `TrashFailed`, show a *second* confirm ("permanently delete?") →
proceed or cancel. Two tokens, one action, no modal call stacks.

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
create-once prompt also avoids a real regressions class: creating and destroying
top-level windows per keystroke is a leak-shaped habit on lanes where window teardown
is not synchronous (the helper's comment in this repository says exactly that:
"create-once, show/hide lifecycle because GTK `remove` does not destroy top-level
windows").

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
follows the honesty rule: `set_close_guard` defaults to `UnsupportedCapability` on
lanes without interception, so a guard you rely on cannot silently fail.

Approve-close mechanics: the guarded window remains under the platform's ownership
until you lift the guard (`set_close_guard(window, false)`) and then close the window
through the normal path (removing it, or letting the platform close now proceed).
Keep the approval in one helper function so "close when clean", "close after confirm",
and "close from the menu" cannot diverge — the same single-exit-path discipline as
Chapter 6.

## How modal behavior differs per lane

Modal dialogs are one of the areas where "native" genuinely means "different in
detail". What the shared model guarantees is the *event shape*; what it does not
promise is pixel-identical presentation:

> **Platform note.** GTK's confirm dialog is a window-modal `MessageDialog` parented
> to the first window — it blocks interaction with that window, not your process.
> Win32's `MessageBoxW` is application-modal and blocking *inside the backend call*,
> with the answer bridged back as a queued event so `Ui::show_confirm_dialog` still
> returns immediately to your code. Both deliver `DialogResponse`; neither promises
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
  tokens match answers to requests; the call never blocks.
- Prompts use a create-once window with `TextInput` + buttons; show/hide, don't
  create/destroy per use.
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
3. Find `TrashFailed` handling in `examples/common/file_manager_ops.rs` (used by
   `gui_file_manager.rs`) and describe in one sentence how the two-confirm sequence
   maps onto the token mechanism.

*Sources:* `src/ui.rs` (`show_confirm_dialog`, close guard, choosers, alerts),
`src/events.rs` (`DialogResponse`, `CloseRequested`), `examples/gui_widget_file_chooser_dialog.rs`,
`examples/gui_widget_alert_dialog.rs`, `examples/common/file_manager_ops.rs`,
`docs/widget-reference.md`.

**Next:** [Chapter 12 — Themes, Styling, and Stock Art](ch-12-themes-styling-artprov.md) →
