# Chapter 10 — Menus, Shortcuts, and Context Menus

![Chapter 10 Illustration](../media/ch10-1792461354036-d3b24801.jpg)

> **The Threshold of Forgetting**  
> *Standing at a fateful crossroads divided by an ivy-clad pillar, a traveler in a yellow coat gazes back toward the warm sunset glow of home, while to her right stretches an endless, misty gallery of identical closed doors. Each door along the foggy corridor represents a branching path, a choice, or a shortcut into the unknown—some accessible only for a single fleeting moment.*
>
> **The Engineering Reality**  
> A menu is a corridor of doors: every command your app offers, laid out where users already know to look. This chapter builds native menu bars and right-click context menus, binds keyboard shortcuts that follow each platform's habits (`Ctrl+S` on Windows and Linux becomes ⌘S on macOS), and shows how to grey out a door when the command behind it cannot run yet.

Menus are the most platform-conventional surface an application has: users navigate
them by muscle memory, OS guidelines prescribe their structure, and accessibility
tooling expects them to exist. This chapter covers the library's menu system end to
end — menu bars, submenus, shortcuts, enabled state, and right-click context menus —
including the accelerator contract from Chapter 9 that determines exactly what your
keyboard handlers will and will not observe.

**In this chapter:**

- The three ids: `MenuId`, `MenuItemId`, and why items are addressed separately.
- Building a menu bar: submenus, items, shortcuts, attachment.
- Shortcut syntax and the accelerator/`KeyDown` contract.
- Menu wiring patterns, including `Ui::activate` reuse.
- State-dependent commands: `set_menu_item_enabled`.
- Context menus: `attach_context_menu` and the right-click flow.

## Menu identity

| Windows · Win32 | macOS · Cocoa | Linux · GTK4 |
|:---:|:---:|:---:|
| [![Native menu bar and shortcuts on Windows Win32](../../docs/screenshots/windows/widgets/gui_menu_example.png)](../../docs/screenshots/windows/widgets/gui_menu_example.png)<br><sub>Win32 Native</sub> | [![Native menu bar and shortcuts on macOS Cocoa](../../docs/screenshots/macos/widgets/gui_menu_example.png)](../../docs/screenshots/macos/widgets/gui_menu_example.png)<br><sub>Cocoa AppKit</sub> | [![Native menu bar and shortcuts on Linux GTK4](../../docs/screenshots/linux/widgets/gui_menu_example.png)](../../docs/screenshots/linux/widgets/gui_menu_example.png)<br><sub>GTK4 Adwaita</sub> |

*Figure 10.1: Native menu bar launch state across the desktop triad (gui_menu_example); GTK and Windows display closed in-window menu headers (submenus and accelerators remain unexpanded), while Cocoa's window crop omits the system global menu bar.*

Menus are not widgets, and the library models them accordingly: three values cross
the seam, defined in `crates/native-gui-core/src/menus.rs`:

<!-- sample: standalone crate=native-gui -->
```rust
pub struct MenuId(pub u64);        // a menu container (the bar or a submenu)
pub struct MenuItemId(pub u64);    // a selectable item
```

(Widget ids remain the third family, `WidgetId`.) The split matters because menus have
a different lifecycle than widgets: you create a menu once, attach it to a window (or
to a widget as a context menu), and from then on you address *items* — for enablement,
for event routing, for testing.

## Building a menu bar

The whole menu API is five calls deep. From the notepad example, flattened:

```rust
let menu_id = ui.create_menu()?;                              // the bar
let file_menu = ui.add_submenu(menu_id, "File")?;             // a submenu under it
let mi_new = ui.add_menu_item(file_menu, "New")?;
let mi_open = ui.add_menu_item(file_menu, "Open")?;
let mi_quit = ui.add_menu_item_with_shortcut(file_menu, "Quit", Some("Ctrl+Q"))?;

ui.attach_menu_to_window(window_id, menu_id)?;                // present it
```

Selection arrives as one event family, regardless of which lane built the menu:

```rust
UiEvent::MenuItemSelected { menu_id, item_id }
```

`item_id` is what your handler matches on — and what `Routes<M>` maps to messages:

```rust
routes.on_menu(mi_quit, Msg::Quit);
routes.on_menu(mi_new, Msg::NewDocument);
```

Context menus reuse the same machinery: you build an ordinary menu and attach it to
a *widget* instead of a window (below).

### Mutable menu rows

Menus also support session-driven content without a backend-specific rebuild:
`set_menu_item_text(item, label)` relabels a row, `insert_menu_item(menu, index,
label)` (or its shortcut form) inserts one at an index, and `remove_menu_item` /
`remove_submenu` drop rows and nested menus. The shared model keeps submenu slots in
the same ordering space as ordinary items, but assigns them distinct ids, so inserting
before a submenu or removing it never aliases a selectable command. Removing an item
also discards its callback; removing a submenu recursively clears its descendants.

All four desktop backends implement dynamic menu operations natively:
- **Win32:** Maps insertions, label mutations, and deletions directly to native Win32 menu APIs (`ModifyMenuW`, `InsertMenuItemW`, `RemoveMenu`, `DrawMenuBar`).
- **GTK4:** Dynamically mutates the underlying `gio::Menu` model (`set_menu_item_text`, `insert_menu_item`, `remove_menu_item`, `remove_submenu`), refreshing the application window's menu bar without rebuilding the hierarchy.
- **Cocoa:** Bridges to AppKit's `NSMenu` / `NSMenuItem` (`setTitle:`, `insertItem:atIndex:`, `removeItem:`), updating window and application menus live.
- **Mock:** Records items, labels, and ordering in memory for headless verification.
- **Web / TUI:** Non-desktop lanes return the typed fallback `UnsupportedCapability("dynamic_menu_items")` rather than pretending dynamic updates succeeded.

`gui_text_editor` uses this for its `Recent Files` submenu across supported lanes and keeps its file picker as the fallback when dynamic menus are declined (MENU-002, B-395).

### Shortcut syntax

`add_menu_item_with_shortcut(menu, label, Some(spec))` takes one string in a
documented grammar:

- Modifiers: `Ctrl`, `Shift`, `Alt` — combination order as written, e.g.
  `Ctrl+Shift+S`.
- Keys: letters and digits, function keys `F1`–`F24`, and named keys `Enter`,
  `Escape`, `Tab`, `Space`, `Delete`.

Supported examples from the repository's documentation: `Ctrl+Q`, `Ctrl+Shift+S`,
`Alt+F4`, `F5`.

Plain `add_menu_item(menu, label)` takes no shortcut; use the `_with_shortcut` form
(or `insert_menu_item_with_shortcut`) when a row needs one.
`docs/reference/widget-reference.md` keeps the full signature set.

### Access keys

Menu labels can mark a mnemonic with `&` in the shared API — `"&File"`,
`"New &Folder"` — and `&&` writes a literal ampersand. Backends translate the
marker to their toolkit's spelling through `menus::translate_access_keys`:
Win32 keeps `&` (Windows underlines the key and `Alt` opens the menu), GTK rewrites
`&X` to `_X` before its `gio::Menu` labels are built, and Cocoa strips the marker
because macOS menus carry no mnemonic underlines. Write the marker once in the
shared label; if you hand-translate per lane, the spellings drift and one platform
grows a stray `&`.

### The accelerator contract, applied

Recall Chapter 9's ordering rule; menus are where it bites: **a stroke claimed by a
menu accelerator reports `MenuItemSelected` instead of `KeyDown` and produces no
`Char` — but its `KeyUp` is still delivered.** Two practical consequences:

1. You never need to duplicate shortcut handling in a keyboard handler: register the
   accelerator and handle the menu event. The platform's menu system does the
   matching (Win32 accelerators, GTK shortcuts, Cocoa key equivalents), uniformly.
2. Do not build logic that assumes every typed key arrives as `KeyDown`/`Char` —
   menu-claimed strokes will skip both, and your app will look broken on the one
   machine where a menu grabbed the key first.

One exception matters in practice (FS-312): while a text control has focus, its
editing strokes — `Ctrl+C/X/V/Z/Y/A`, `Delete`, `Backspace` — stay with the control
and never fire an accelerator, so a rename field can paste text even though the app
binds `Ctrl+V` to Paste. Chapter 9 carries the full rule; it is why file-manager
menus can advertise `Ctrl+C`/`Delete` without breaking in-place text editing.

```mermaid
flowchart TD
    KEY["Key Press Event from Host OS"] --> FOCUS{"Is Focused Widget a Text Control?<br/>(TextInput / TextArea)"}
    FOCUS -- Yes --> EDIT{"Is Editing Stroke?<br/>(Ctrl+C, Ctrl+V, Backspace, Delete, Arrows)"}
    EDIT -- Yes --> NATIVE["Stay with Native Control<br/>(Process Text Editing in HWND / GtkEntry / NSTextField)"]
    EDIT -- No --> ACCEL{"Matches Registered<br/>Menu Accelerator?"}
    FOCUS -- No --> ACCEL

    ACCEL -- Yes --> MENU_EVT["Emit UiEvent::MenuItemSelected<br/>(Suppress KeyDown & Char; KeyUp delivered)"]
    ACCEL -- No --> NORMAL_KEY["Emit UiEvent::KeyDown & Char<br/>(Normal application keyboard routing)"]
```
*Figure 10.2: The Accelerator Dispatch Contract: prioritizing focused text editing, routing matched shortcuts to MenuItemSelected, and falling through to raw keyboard events.*

> **Platform note.** Accelerator *rendering* is the platform's: Win32 shows the
> accelerator text in menu items, GTK renders its own mnemonics/accelerators per
> theme, and actual key binding is handled by each toolkit's menu machinery. The
> `MenuItemSelected` event is the common denominator; the pixels around it are the
> platform's business.

## Wiring patterns

Three patterns recur in this repository's applications, and each one is worth
copying wholesale.

### Menu items as deferred actions

The notepad example records menu selections into the same deferred-action flags its
toolbar uses (`Chapter 6`), so New/Open/Save have exactly one implementation reachable
from three surfaces (menu bar, toolbar button, keyboard). The rule: **menu handlers
translate to actions; actions are implemented once.**

### Menu item reuses a widget flow via `activate`

Some flows are widget-shaped: the file chooser is a widget whose answer arrives
as an event. "Open…" from the File menu should drive the same chooser, not a
parallel path. `Ui::activate(widget_id)` synthesizes the click:

```rust
routes.on_menu(mi_open, Msg::OpenPressed);

// In update:
Some(Msg::OpenPressed) => ui.activate(open_chooser)?,   // reuses the toolbar flow
```

That one call is why the notepad's toolbar and menu cannot drift apart — there is
one code path, triggered two ways.

The same reasoning now has a shared model behind it. `WidgetKind::Toolbar` (NPC-007,
B-098) replaces ad-hoc horizontal `Container`s of buttons with `Ui::set_toolbar_items`
plus stable `ToolId`s, and reports activation through `ToolActivated`/`ToolToggled`
instead of a bare `Clicked` — so the deferred-action pattern keeps one implementation,
while the model owns radio exclusivity and tool state. Win32 (NPC-008a, B-390), GTK4
(B-435), and Cocoa (NPC-008c, a window-owned `NSToolbar`) compose the real control,
and `gui_widget_toolbar`/`mock_widget_toolbar` (B-393) walk the model end to end —
including each lane's answer for a runtime orientation switch (Chapter 5).

| Windows · Win32 | macOS · Cocoa | Linux · GTK4 |
|:---:|:---:|:---:|
| [![Native Toolbar on Windows Win32](../../docs/screenshots/windows/widgets/gui_widget_toolbar.png)](../../docs/screenshots/windows/widgets/gui_widget_toolbar.png)<br><sub>Win32 Native</sub> | [![Native Toolbar on macOS Cocoa](../../docs/screenshots/macos/widgets/gui_widget_toolbar.png)](../../docs/screenshots/macos/widgets/gui_widget_toolbar.png)<br><sub>Cocoa AppKit</sub> | [![Native Toolbar on Linux GTK4](../../docs/screenshots/linux/widgets/gui_widget_toolbar.png)](../../docs/screenshots/linux/widgets/gui_widget_toolbar.png)<br><sub>GTK4 Adwaita</sub> |

*Figure 10.3: Native toolbar strip composed across Windows Win32, macOS Cocoa, and Linux GTK4 with checkable, radio, and push tools (gui_widget_toolbar).*

### State-dependent commands

Menus that offer Undo, Redo, Clear, or Save should reflect whether they can act.
`Ui::set_menu_item_enabled(item_id, enabled)` (contract in the `Backend` trait,
`B-306`) toggles the native enabled state so the item greys out instead of looking
actionable. The capability is truthful by default: a lane without a mapping returns
`UnsupportedCapability` rather than claiming the item changed.

```rust
ui.set_menu_item_enabled(mi_save, doc.is_dirty())?;
ui.set_menu_item_enabled(mi_undo, history.can_undo())?;
```

Call it from your render step — it is a `set_*` like any other, and combining it with
`Bindings` (which does not cache menu items yet; a hand-rolled one-line guard is
fine) keeps idle frames quiet.

## Context menus

`Ui::attach_context_menu(widget_id, menu_id)` binds a menu to a widget's
right-click. The backend does the platform dance — GTK pops a `PopoverMenu` from a
right-click gesture; Win32 answers `WM_CONTEXTMENU` with `TrackPopupMenuW`; Cocoa
sets the view's `menu`, which AppKit shows on right-click (COCOA-005); the
selection then arrives as `MenuItemSelected` through the same bridge menu-bar items
use (Chapter 19's `WM_BRIDGED_COMMAND` path) — so your event code cannot tell the
difference between a menu-bar click and a context-menu click. That is the design
goal: **one menu vocabulary, two presentation surfaces.**

A context menu for a file grid, abridged from the file manager's ops menu:

```rust
let ctx = ui.create_menu()?;
let ctx_open = ui.add_menu_item(ctx, "Open")?;
let ctx_rename = ui.add_menu_item(ctx, "Rename…")?;
let ctx_delete = ui.add_menu_item(ctx, "Delete")?;
// ...
ui.attach_context_menu(grid, ctx)?;
ui.attach_context_menu(tree, ctx)?;      // the same menu can serve several widgets

routes.on_menu(ctx_open, Msg::Open);
routes.on_menu(ctx_rename, Msg::Rename);
routes.on_menu(ctx_delete, Msg::Delete);
```

Two subtleties from real use (both are in the file manager's history):

- **The menu fires with the *widget's* current selection, not the click coordinates.**
  Your handler uses the selection state as usual; right-clicking a row usually
  selects it first (the platform gestures do this for you on GTK; the Win32 path
  reuses listbox selection semantics). Decide the behavior you want and test it in
  the headless twin with Mock's context-menu association (the Mock backend records
  the binding and lets tests dispatch the selection).
- **One menu can serve multiple widgets** when the action set is identical (grid and
  tree both offering Open/Rename/Delete in the file manager). The *event* carries
  `menu_id` and `item_id`, not the owning widget — if your handler needs to know
  which surface was used, register distinct routes or track the last-focused
  widget's id yourself.

## Testing menus headlessly

Menus are fully testable on Mock: create, attach, and selection events are all
recorded/dispatched in-memory. The repository's pattern:

<!-- sample: standalone crate=native-gui -->
```rust
use native_gui::backend::mock::MockBackend;
use native_gui::{Ui, UiEvent, WidgetKind};

fn main() -> native_gui::GuiResult<()> {
    let mut ui = Ui::new(MockBackend::default());
    let window = ui.create(WidgetKind::Window, Some("App"))?;
    let menu = ui.create_menu()?;
    let file = ui.add_submenu(menu, "File")?;
    let quit = ui.add_menu_item(file, "Quit")?;
    ui.attach_menu_to_window(window, menu)?;

    // Simulate the platform reporting the selection, then dispatch it:
    ui.backend_mut()
        .push_event(UiEvent::MenuItemSelected { menu_id: file, item_id: quit });
    let mut quit_seen = false;
    ui.dispatch_events(|event| {
        if let UiEvent::MenuItemSelected { item_id, .. } = event {
            quit_seen = item_id == quit;
        }
    })?;
    assert!(quit_seen, "the Quit item must route to its handler");
    Ok(())
}
```

Chapter 24 places this idiom in the wider test matrix; the takeaway here is that
"the menu item wires to the right action" is an assertion you can make in CI, not a
manual QA item. The same pattern covers context menus (`attach_context_menu`) and
accelerator-driven items.

## A full menu-bar blueprint

Across the repository's applications, a conventional desktop menu bar settles into
the same six-menu topology, and the file manager's bar is the fullest worked example:

| Menu | Items (with shortcuts) | Notes |
|---|---|---|
| **File** | New (Ctrl+N), Open… (Ctrl+O), Save (Ctrl+S), Save As… (Ctrl+Shift+S), separator, Close/Exit (Ctrl+Q) | Open/Save reuse chooser widgets via `activate` |
| **Edit** | Undo (Ctrl+Z), Redo (Ctrl+Y), separator, Cut (Ctrl+X), Copy (Ctrl+C), Paste (Ctrl+V) | Enablement follows selection/clipboard state |
| **View** | Refresh (F5), sort options, Show Hidden, dual-pane toggle | State-dependent toggles via `set_menu_item_enabled`/check-like routes |
| **Go** | Back (Alt+Left), Forward (Alt+Right), Up (Alt+Up), Home, bookmarks, Add/Remove Bookmark | Navigation history lives in the core |
| **Tools** | Find… (Ctrl+F), Properties (Alt+Enter) | Prompts are create-once dialogs (Chapter 11) |
| **Help** | About, Keyboard Shortcuts | About shows the version; keep it lightweight |

Three construction rules keep the bar maintainable:

1. **Build a helper per menu.** The file manager creates each submenu in its own
   small function returning the item ids you will route; the main function reads as
   a table of contents.
2. **Route, don't nest.** Every item maps to one `Msg` variant through `on_menu`;
   no menu handler performs work directly (deferred-action pattern, Chapter 6).
3. **Mirror the bar in the context menu deliberately.** Where a context menu
   duplicates an item (Open, Rename, Delete), share the message, not the code — and
   where it deliberately differs (no "New Window" on a row), say so in a comment.

Shortcut style follows platform convention: you write `Ctrl+S` once, Win32 and GTK
bind Ctrl, and Cocoa maps `Ctrl` (or `Cmd`) to the Command key, so Mac users press
⌘S as they expect. The shared grammar names the keys; the platform owns the chord
glyphs users see.

## Summary

- Menus are first-class shared model citizens with their own ids (`MenuId`,
  `MenuItemId`); selections arrive as `MenuItemSelected { menu_id, item_id }`.
- The API is five calls: `create_menu`, `add_submenu`, `add_menu_item`
  (`_with_shortcut`), `attach_menu_to_window`.
- Shortcut grammar: `Ctrl`/`Shift`/`Alt` plus letters, digits, `F1`–`F24`, and named
  keys; the platform's menu machinery does the binding.
- Accelerator contract: claimed strokes report `MenuItemSelected`, no
  `KeyDown`/`Char`, always a `KeyUp` — never duplicate shortcut handling.
- Patterns: menu → deferred action (single implementation), `Ui::activate` to reuse
  widget flows, `set_menu_item_enabled` for state-dependent commands.
- Context menus: `attach_context_menu(widget, menu)`; one menu can serve several
  widgets; selection semantics follow the widget, not the pointer.

## Try it

1. In the notepad example, add an Edit → Select All menu item that selects the whole
   text area with `ui.set_text_selection` (Chapter 6 covers its arguments). Wire it through the
   deferred-action pattern, not directly in the handler.
2. Attach the existing Edit menu (Copy/Paste) as a context menu to the text area and
   verify in a Mock test that a dispatched `MenuItemSelected` reaches the same
   routes as the menu-bar version.
3. Give the Save item state-dependent enablement (`set_menu_item_enabled` from the
   document's dirty flag) and observe the greying on your platform. On a lane without
   the capability, catch the `UnsupportedCapability` and decide the fallback.

*Sources:* `crates/native-gui-core/src/menus.rs`, `crates/native-gui-core/src/ui.rs` (menu APIs), `README.md` (shortcut formats),
`apps/native-gui-examples/examples/gui_menu_example.rs`, `apps/native-gui-examples/examples/gui_file_manager.rs` (context menu usage),
`docs/reference/widget-reference.md`.

**Next:** [Chapter 11 — Dialogs, Pickers, and Modals](ch-11-dialogs-and-modals.md) →
