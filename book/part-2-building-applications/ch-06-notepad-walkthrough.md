# Chapter 6 — Anatomy of a Real App: Notepad

![Chapter 6 Illustration](../media/ch06-1792459650949-c8fa3756.jpg)

> **The Letters That Would Not Stay Buried**  
> *In the quiet seclusion of a dusty attic lit by a solitary candle and a rainy skylight, a young woman unties a black ribbon to read forgotten correspondence. Beside her sits a spiral notebook cataloging every revelation, surrounded by vintage portrait photographs and a pinned map. On the roof beams above, a silent black cat keeps vigil over the unburied words.*
>
> **The Engineering Reality**  
> The letters in the attic outlasted the people who wrote them because someone kept them safe. A text editor's first job is the same: never lose the user's words. This chapter takes apart the repository's notepad example, `gui_text_editor`. You will see where the rules live (a plain Rust `Document` with its own tests), how the window, menus, and toolbar are wired, how unsaved changes are tracked and guarded, and how a headless twin checks the whole thing without opening a window.

Counter apps teach syntax; real apps teach architecture. This chapter dissects the
repository's notepad example — a complete text editor with file open/save, dirty
tracking, undo/redo, find & replace, go to line, recent files, reload when the file
changes on disk, menus, and a headless test twin —
because it establishes the pattern that every application in this repository
converges on: **a backend-agnostic core, wrapped by a thin native shell, verified by
a headless walkthrough.** You will use this pattern for the rest of your career with
this library, so it is worth studying slowly.

**In this chapter:**

- Why application logic should not know the library exists.
- The `Document` core: fields, operations, undo history, find & replace, and its
  unit tests.
- The declarative shell: how `gui_text_editor` builds its window, toolbar, and menus.
- The event loop: routing text changes, chooser selections, and menu items.
- Dirty tracking, status feedback, and Save As.
- Undo/redo, find & replace, and the recent-files list (the `APP-001` polish pack).
- The headless twin: `mock_text_editor` and its fifteen scenarios.
- The lessons the project learned doing this twice (see also `mock_calculator`).

## The shape: core + shell + twin

| Windows · Win32 | macOS · Cocoa | Linux · GTK4 |
|:---:|:---:|:---:|
| [![Text Editor running on Windows Win32](../../docs/screenshots/windows/apps/gui_text_editor.png)](../../docs/screenshots/windows/apps/gui_text_editor.png)<br><sub>Win32 Native</sub> | [![Text Editor running on macOS Cocoa](../../docs/screenshots/macos/apps/gui_text_editor.png)](../../docs/screenshots/macos/apps/gui_text_editor.png)<br><sub>Cocoa AppKit</sub> | [![Text Editor running on Linux GTK4](../../docs/screenshots/linux/apps/gui_text_editor.png)](../../docs/screenshots/linux/apps/gui_text_editor.png)<br><sub>GTK4 Adwaita</sub> |

*Figure 6.1: The repository's Text Editor example running across Windows Win32, macOS Cocoa, and Linux GTK4 (gui_text_editor).* 

The repository's application examples — notepad, calculator, todo board, file
manager, paint, photo gallery, and the WYSIWYG builder — all live in the
`apps/native-gui-examples/` crate (throughout this book, paths written as `examples/...`
refer to `apps/native-gui-examples/examples/...`) and all share one structure:

```text
examples/common/<app>_core.rs     pure Rust: state, rules, persistence
examples/gui_<app>.rs             native shell: widgets, events, presentation
examples/mock_<app>.rs            headless walkthrough: exercises the core
```

```mermaid
flowchart TD
    subgraph APP_CORE["Shared Application Core (examples/common/text_editor_core.rs)"]
        DOC["Document\nText, saved baseline, undo history"]
        ACTIONS["Pure Document Actions\nopen(), save(), set_text(), undo(), replace_all()"]
        DOC --- ACTIONS
    end

    subgraph NATIVE_SHELL["Native Shell (examples/gui_text_editor.rs)"]
        UI["Ui(B: Backend)\nWindow, TextArea, Menus, Dialogs"]
        EV["Event Loop & Routes\nDispatch UiEvent to Actions"]
        UI --- EV
    end

    subgraph HEADLESS_TWIN["Headless Twin (tests / mock_text_editor)"]
        MOCK["MockBackend\nDeterministic In-Memory Assertions"]
        SCENARIOS["15 Functional Scenarios\nOpen/Save, Dirty Guards, Undo"]
        MOCK --- SCENARIOS
    end

    NATIVE_SHELL -->|mutates & reads| APP_CORE
    HEADLESS_TWIN -->|exercises & asserts| APP_CORE
```
*Figure 6.2: The Core + Shell + Twin Architecture: decoupling pure document state from native shell presentation and headless verification walkthroughs.*

The core file deliberately has **no `Native GUI` dependency**. Look at the header
of `apps/native-gui-examples/examples/common/text_editor_core.rs`:

<!-- sample: standalone crate=native-gui -->
```rust
//! Backend-agnostic textpad document model (defense review R-01, backlog
//! B-039; polish pack APP-001, backlog B-274). Pure Rust — no
//! `native-gui` dependency — so the whole document workflow (open, save,
//! dirty tracking, undo/redo, find & replace, recent files) is unit-testable
//! headlessly.
```

That one sentence encodes an architectural bet with three payoffs:

1. **The rules are tested without a GUI.** Dirty tracking, save semantics, and error
   paths run as ordinary `cargo test` unit tests on every platform, in milliseconds.
2. **The shell stays thin.** `gui_text_editor` contains widgets and event translation —
   and almost no logic. When you find a bug in the *rules*, you fix it in one place
   that has tests.
3. **The headless twin is faithful.** `mock_text_editor` drives the same core through the
   same operations the native app performs, so "it works headlessly" is a statement
   about application behavior, not about widget plumbing.

This is the AGENTS.md convention made concrete: *separate infrastructure and native
concerns from application concerns.* The case studies in Part V show the same
skeleton scaled to five-figure line counts.

## The core: `Document`

The notepad core models a handful of pieces of state — where the file lives, what it
says, what it said when last saved, its undo history, and a small fingerprint of the
file on disk — plus the operations the editor needs. Here is the public surface,
abridged only in its doc comments:

```rust
pub struct Document {
    path: Option<PathBuf>,   // where it lives, if anywhere
    text: String,            // what it says
    saved_text: String,      // content as of the last new/open/save
    history: Vec<String>,    // committed snapshots, oldest first
    cursor: usize,           // index of the current committed snapshot
    disk_stamp: Option<(u64, Option<SystemTime>)>, // size + modified time on disk
}

impl Document {
    pub fn new() -> Self;                       // empty, untitled, clean
    pub fn path(&self) -> Option<&Path>;
    pub fn text(&self) -> &str;
    pub fn is_dirty(&self) -> bool;             // derived, not stored
    pub fn line_offset(&self, line: usize) -> Option<usize>; // for Go to line

    pub fn take_disk_change(&mut self) -> bool; // did the file change on disk?
    pub fn reload(&mut self, discard_dirty: bool) -> Result<bool, String>;

    pub fn set_text(&mut self, text: String);   // live text; history untouched
    pub fn commit_edit(&mut self);              // close the current edit group
    pub fn can_undo(&self) -> bool;
    pub fn can_redo(&self) -> bool;
    pub fn undo(&mut self) -> bool;
    pub fn redo(&mut self) -> bool;

    pub fn find_next(&self, needle: &str, from: usize, case_sensitive: bool)
        -> Option<usize>;                       // wraps to the start
    pub fn match_count(&self, needle: &str, case_sensitive: bool) -> usize;
    pub fn match_ordinal(&self, needle: &str, index: usize, case_sensitive: bool)
        -> Option<usize>;                       // 1-based, for status lines
    pub fn replace_next(&mut self, needle: &str, replacement: &str, from: usize,
        case_sensitive: bool) -> Option<usize>;
    pub fn replace_all(&mut self, needle: &str, replacement: &str,
        case_sensitive: bool) -> usize;

    pub fn new_document(&mut self);             // reset to empty/untitled/clean
    pub fn open(&mut self, path: &Path) -> Result<(), String>;
    pub fn save(&mut self) -> Result<Option<PathBuf>, String>;
    pub fn save_as(&mut self, path: &Path) -> Result<PathBuf, String>;
}

pub struct RecentFiles { /* Vec<PathBuf>, most recent first */ }

impl RecentFiles {
    pub fn files(&self) -> &[PathBuf];
    pub fn record(&mut self, path: &Path);      // dedupe, move to front, cap
    pub fn remove(&mut self, path: &Path);
    pub fn clear(&mut self);
    pub fn load(file: &Path) -> Self;           // missing/foreign => empty
    pub fn save(&self, file: &Path) -> std::io::Result<()>;   // atomic
    pub fn default_path(data_dir: &Path) -> PathBuf;
}
```

Seven design decisions in that surface are worth naming, because they recur in every
core you will write:

**Fallible operations return `Result<_, String>`.** The core does not know about
`GuiError`; it reports failures as messages, and the *shell* decides how to present
them (the status label). Keeping the core library-agnostic is what makes it testable
in isolation — the cost is a thin translation layer, which is trivial compared to the
testing benefit.

**`save` distinguishes "no target" from "failure".** `Ok(None)` means "there is
nothing to save to; ask the user", `Ok(Some(path))` means saved, `Err(msg)` means the
write failed. This three-way result is why the shell's Save menu item can reuse the
Save As flow when the document is untitled — a case that is easy to get wrong when
`save` just returns `Result<()>`.

**Dirty state is derived, not stored.** `is_dirty` compares the live text with the
text the document was last saved, opened, or created with — there is no `dirty` flag
to keep in sync. Two rules fall out of that for free: program code echoing widget
state back into the model can never flip a clean document to dirty by accident, and
**undoing back to the saved text makes the title's `*` disappear** while redoing away
from it brings the star back. A stored flag would have to be recomputed on every
history move, and would drift the first time somebody forgot.

**History is snapshot-based at edit-group granularity.** `set_text` only moves the
live text; `commit_edit` appends the *current* text as a new snapshot and drops any
redo tail. The shell commits at command boundaries, so a burst of typing collapses
into a single undo step, and `replace_all` is one step no matter how many matches it
rewrote. The history is bounded (`MAX_HISTORY = 128` snapshots); the oldest fall off
first, and `undo`/`redo` report `false` at the ends instead of panicking. The
alternative — diffing or command objects — buys finer granularity at the cost of a
much larger surface; an editor that acts on whole documents rarely needs it, and the
WYSIWYG builder (Chapter 32) shows the command-object design where it *is* needed.

**`open` and `save_as` are transactional where it counts.** `open` reads first and
only then replaces the document, so a failed read leaves the existing document
untouched — the kind of guarantee an early review asked for (`N-05`/`N-06`, tracked
in the backlog), and the kind you should write tests for. Both also restart the history at the new content and mark it saved: the document
you just opened has nothing to undo *into*, so a file load can never undo past its own
first character. `save` commits the pending edit group first, which is what makes
"undo past the save point, redo back onto it" land exactly on the clean state.

**The recent-files list is a second, separately versioned model.** `RecentFiles`
keeps a most-recent-first list, deduplicated and capped at ten entries, and persists
it as JSON (`version: 1`, atomic temp-file + rename) under `Ui::app_data_dir()`.
Missing files, unreadable JSON, and unknown schema versions all load as an *empty
list* rather than an error: a convenience list must never be able to stop the app from
starting. Chapter 16 returns to that split between "data the user cannot lose" and
"data that can always be rebuilt".

**Changes on disk never erase your work.** If another program rewrites the open
file, `take_disk_change` notices (it compares the file's size and modified time once
per polling interval), and `reload` decides what happens: a clean document simply
reloads, while a dirty one reloads only if you pass `discard_dirty = true` — which
the shell does only after the user says yes in a confirm dialog. A file that has
vanished never wipes the text you are looking at.

Those tests exist, in the same file, and all are headless: nine lifecycle tests
(`new_document_is_empty_and_clean`, `set_text_marks_dirty_only_on_change`,
`new_document_resets_state`, `save_without_target_returns_none`,
`save_as_writes_and_clears_dirty`, `open_loads_and_clears_dirty`,
`save_round_trips_through_current_path`,
`failed_save_preserves_the_existing_file_and_dirty_state`,
`open_missing_file_errors`), six history
tests (`typing_bursts_commit_as_one_undo_step`, `committed_edits_undo_and_redo_in_order`,
`typing_after_undo_drops_the_redo_tail`,
`undo_past_the_save_point_clears_and_redo_restores_dirty`,
`open_and_new_restart_the_history`, `history_is_bounded_by_max_history`), six
find/replace tests (wrap-around, case folding, non-overlapping counts, ordinals,
replace-next, replace-all-as-one-step, non-ASCII offsets), two recent-files tests
(dedupe/cap/removal, and the versioned round trip with the foreign-version and
missing-file cases), and two newer ones for Go to line
(`go_to_line_uses_character_offsets`) and safe reloading
(`reload_preserves_dirty_text_until_confirmed_and_missing_file_never_erases`).
Twenty-five tests, no GUI, run everywhere:

```bash
cargo test --example mock_text_editor -- text_editor_core
```

## The shell: `gui_text_editor`

The native entry point builds a declarative tree using the module's small builder
API — `Window`, `Container`, `TextArea`, and `Label` — and binds captured ids as it
goes. The tree reserves a horizontal row for the toolbar:

```rust
let mut app = Window::new("Text Editor")
    .bind_id(&mut window_id)
    .size(840.0, 520.0)
    .bg_color(Color::rgb(240, 240, 240))
    .child(
        Container::vertical()
            .bind_id(&mut content_id)
            .percent_size(1.0, 1.0)
            .child(
                Container::horizontal()
                    .bind_id(&mut toolbar_row)
                    .min_height(36.0)
                    .padding(8.0)
                    .gap(8.0, 8.0),
            )
            .child(TextArea::new(&initial_text).bind_id(&mut text_area).flex_grow(1.0))
            .child(Label::new(&initial_status).bind_id(&mut status_label).padding(6.0)),
    );

ui.render(&mut app).expect("failed to render declarative UI");
```

The shell then attaches a real `WidgetKind::Toolbar` to that row. Its tools use
portable stock-art roles instead of hand-drawn images:

```rust
let toolbar = ui
    .create_with(WidgetKind::Toolbar, |spec| {
        spec.toolbar_items = notepad_toolbar_items(false, false);
    })
    .expect("create toolbar");
ui.attach(toolbar_row, toolbar).expect("attach toolbar");

ToolbarItem::Tool(
    ToolSpec::new(TOOL_OPEN, "Open")
        .with_icon(IconRole::Open)
        .with_display(ToolDisplay::IconOnly)
        .with_tooltip("Open a file"),
)
```

The toolbar has New, Open, Save, Save As, Undo, Redo, and Find actions. Their
portable roles are New, Open, Save, Save, Undo, Redo, and Search; labels remain
accessible names and tooltips explain the icon-only controls. `ToolActivated`
feeds the same deferred action flags as the File and Edit menus, so each command
has one behavior path. Undo and Redo are disabled until `Document::can_undo` or
`can_redo` says they can change the document. The file chooser widgets remain
attached as hidden activation targets; Save As uses `FileChooserMode::SaveFile`.

Chapter 8 explains this declarative layer (`crates/native-gui-core/src/declarative.rs`) in full — the
`Node` builder, the layout style fields exposed as methods (`padding`, `gap`,
`flex_grow`, `percent_size`, `flex_wrap`, alignment), and how `render` lowers the
tree into `Ui::create`/`attach` calls. For this chapter, note what the tree *says*:
a window containing a vertical stack of a native toolbar, a growing text area, and
a status label. The layout intent is declarative; the native widgets underneath
are whatever the lane builds. The toolbar opts into the stock art provider
(Chapter 12), so the platform resolves the familiar file and edit actions.

Next comes the menu bar, built imperatively because menus are not widgets:

```rust
let menu_id = ui.create_menu()?;
let file_menu = ui.add_submenu(menu_id, "File")?;
let mi_new  = ui.add_menu_item(file_menu, "New")?;
let mi_open = ui.add_menu_item(file_menu, "Open")?;
let mi_open_recent = ui.add_menu_item(file_menu, "Open Recent...")?; // fallback
let recent_menu = ui.add_submenu(file_menu, "Recent Files")?;
// ... Save, Save As..., Exit ...
let edit_menu = ui.add_submenu(menu_id, "Edit")?;
// ... Undo, Redo, Find..., Find Next, Replace All, Copy, Paste ...
ui.attach_menu_to_window(window_id, menu_id)?;
```

Then the window is sized, laid out, shown, and — importantly — **registered as the
layout root**:

```rust
ui.set_size(window_id, 600, 480)?;
ui.compute_layout(window_id, 600.0, 480.0)?;
ui.show(window_id)?;
// Library-managed resize: `dispatch_events` recomputes the layout whenever the
// window is resized. No manual resize plumbing.
ui.set_layout_root(window_id)?;
```

The `600×480` pass is an initial layout seed, not a permanent GTK viewport.
GTK reports the mapped client allocation and subsequent size changes as
`WindowResized`; `dispatch_events` recomputes the registered root before the
application handler. Computed flex sizes are translated into GTK expansion,
while GTK boxes keep responsibility for placing their own flow children. This
avoids pinning the editor to its initial `600×420` size or applying a second
margin on top of the box's layout.

The comment is a small monument to a repeated lesson in this codebase's history:
before `set_layout_root` existed (`B-010`, `B-013`, `B-037`), every example
hand-rolled a `WindowResized` arm plus a manual `compute_layout` call. The pattern
was so common that the library absorbed it. When you find yourself duplicating
plumbing across two applications, that is the moment to file a library item — the
improvement loop from `AGENTS.md`, in action.

### State in the shell

The document lives in an `Rc<RefCell<Document>>` referenced by the closures:

```rust
let doc: Rc<RefCell<text_editor_core::Document>> =
    Rc::new(RefCell::new(text_editor_core::Document::new()));
```

Is `Rc<RefCell<...>>` the *recommended* pattern for production applications? It is
the pragmatic one for a mid-sized example: single-threaded, no ceremony, zero
dependencies. For larger applications, Part II's later chapters show the structured
alternatives this same project uses: `Signal<T>` for reactive state with observers
(Chapter 8), `UiProxy` for cross-thread updates (Chapter 15), and the command/apply
architecture of the WYSIWYG builder (Chapter 32). Start with `Rc<RefCell<...>>`; move
on when you feel the friction.

### The event loop

The shell runs a dispatch loop whose handler is a single `match` over `UiEvent` —
and here the chapter reaches the pattern's one genuinely subtle part, the handling of
*deferred actions*:

```rust
while !should_exit.get() {
    let mut load_file = None;
    let mut save_as_path = None;
    let mut save_file = false;
    let mut new_document = false;
    // ... one flag per deferred action ...

    ui.dispatch_events(|event| {
        match event {
            UiEvent::TextChanged { widget_id, text } if *widget_id == text_area => {
                doc.borrow_mut().set_text(text.clone());
            }
            UiEvent::SelectionChanged { widget_id, selected, .. }
                if *widget_id == open_btn || *widget_id == save_as_btn => {
                if let Some(path) = selected { /* record load_file / save_as_path */ }
            }
            UiEvent::MenuItemSelected { item_id, .. } => {
                // map menu ids onto the same deferred flags
            }
            _ => {}
        }
    });

    // Apply the deferred actions AFTER the event pass:
    // file I/O, dirty guards, title + status updates.
}
```

Why defer? Because the handler runs while `Ui` is borrowing widgets to dispatch, and
because some actions *trigger further events* (activating the Open chooser, showing a
confirm dialog). Deferring action application to after the event pass keeps the
handler free of re-entrant UI mutation and makes the action set explicit — the local
flags double as a readable summary of "what this frame can do". Chapter 9 discusses
the re-entrancy rules that motivate the pattern.

After the pass, the shell applies the actions against the core:

- **New** — refuse when dirty (status message explains; see the note below),
  otherwise `new_document()` and refresh the text area via `ui.set_text`.
- **Open** — read through `Document::open`; on success refresh the text area, the
  window title, and the status; on failure report to the status label. A failed open
  leaves the document untouched.
- **Save** — `Document::save`; `Ok(None)` activates the Save As chooser (the same
  deferred-action mechanism, one pass later); `Err` reports to the status label.
- **Save As** — `save_as` with the chooser's path.
- **Exit** — sets `should_exit`, which the loop checks; the window close callback
  sets the same flag, so the X button and the menu item share one exit path.
- **Copy / Paste** — the shared clipboard APIs (`Ui::copy_to_clipboard` /
  `paste_from_clipboard`), which Chapter 11 and 16 revisit.
- **Undo / Redo** — `commit_edit()` first (closing the typing group), then
  `undo()`/`redo()`; on a real move the text area is rewritten from the core and the
  status says so. `can_undo`/`can_redo` drive `set_menu_item_enabled` every frame, so
  the items grey out instead of silently doing nothing.
- **Find / Replace** — the search cursor (`find_cursor`) advances through the core's
  byte offsets, and every step reports textually: `Found "x" at byte 12 — match 2 of
  3`, `Replaced 4 occurrence(s) of "x"`. Find does not highlight the match yet, so
  the *report* is text and the *truth* stays in the core.
- **Go to line** — `Ctrl+G` (or Edit ▸ Go to line…) opens a small window; the core's
  `line_offset` turns the line number into a character offset, and
  `ui.set_text_selection(text_area, offset, offset)` moves the caret there.
- **Reload** — about once a second the shell asks `take_disk_change`; if the file
  changed and you have unsaved edits, `ui.show_confirm_dialog` asks before
  `reload(true)` replaces them.
- **Open Recent** — picking a path from the MRU list falls into the same load path as
  Open (dirty guard included), and every successful open or Save As records the file
  back into the list and persists it.

The title doubles as the dirty indicator — `Text Editor *` while there are unsaved
changes — and the status label carries every transient message. Both replaced
`println!`/`eprintln!` usage in an earlier revision (`B-034`, `B-035`); a GUI app
should speak through its GUI.

> **Honesty.** The dirty-guard on New/Open *refuses* the action with a status
> message; it does not yet raise a native "discard changes?" confirmation dialog.
> The editor already uses the library's programmatic confirm flow
> (`Ui::show_confirm_dialog`, `UiEvent::DialogResponse`; `B-032`) for one case —
> asking before a changed-on-disk reload throws away your edits — so New and Open
> could adopt the same pattern. This is exactly the kind of small debt the project
> records rather than hides.

## Undo, find, and recents in the shell

The polish pack (`APP-001`) is a case study in keeping a shell thin while the
*surface* grows. Three pieces of shell work, in increasing order of interest.

**Undo/Redo are two menu items and one commit call.** The only subtlety is *when* to
close an edit group:

```rust
if undo_request {
    doc.borrow_mut().commit_edit();     // close the typing group first
    if doc.borrow_mut().undo() {
        let content = doc.borrow().text().to_owned();
        let _ = ui.set_text(text_area, &content);
        find_cursor = 0;
        let _ = ui.set_text(status_label, "Undo");
    } else {
        let _ = ui.set_text(status_label, "Nothing to undo");
    }
}
```

Snapshots, redo tails, save points, and the 128-entry bound all live in the core and
are covered by its tests. The menu items read their enabled state from the model, so
the UI can never disagree with it about what is possible:

```rust
let _ = ui.set_menu_item_enabled(mi_undo, doc.borrow().can_undo());
let _ = ui.set_menu_item_enabled(mi_redo, doc.borrow().can_redo());
```

**Find & Replace lives in its own window.** `build_find_prompt` creates the window
once — find and replace inputs, a `Match case` checkbox, `Find Next` / `Replace` /
`Replace All` / `Close` buttons, and a status label — and `ui.hide`s it; the Edit menu
shows it again on demand. The window is not the feature: its buttons read the inputs,
call the core, and write the answer back into the text area and the status lines.
Nothing about searching is implemented in the shell, which is why `find_next` can
wrap, count ordinals, and stay in bounds on multi-byte text without a pixel involved.
It also shows why keeping the truth in the core pays off. The *report* is text
(`match 2 of 3 at byte 12`) while the *truth* is a core offset. The library now has a
selection API (`Ui::set_text_selection`, which Go to line already uses), so
highlighting a find match is a presentation-only change — with one catch to watch:
find offsets count bytes, while text selections count characters, so the shell must
convert between them for non-ASCII text.

**Open Recent now has a dynamic menu projection.** When a lane supports MENU-002,
the shell projects its MRU into the `Recent Files` submenu after load, save, removal,
or clear; selecting a row reuses the same dirty-guarded load path as Open. The
create-once picker window (`DataList` plus `Open` / `Remove` / `Clear List`) remains
reachable through `Open Recent...` where a backend returns the typed
`dynamic_menu_items` capability refusal. This keeps the model and fallback consistent
while Win32 and Mock exercise the mutable-row contract (B-395).

## The headless twin: `mock_text_editor`

`apps/native-gui-examples/examples/mock_text_editor.rs` runs with **default features** — no display, no toolkit —
and walks the core through fifteen scenarios: fresh state, editing, dirty flag
behavior, save-without-target, save-as round-trip, open, failed open leaving the
document intact, undo/redo stepping, typing-burst grouping, save-point dirty
transitions (clean after undoing to the saved text, dirty again after redoing away),
find next with wrap and case sensitivity, replace-all-as-one-step, replace-next
advancing through the document, the recent-files rules (dedupe, cap, persistence,
foreign-version rejection), and the mirrored Mock widget graph — text area, find
input, recents list, and status label, six widgets under one shown window. Each
scenario prints PASS/FAIL and the process exits non-zero if any fail, which makes the
walkthrough CI-usable as a binary.

The twin matters for a reason beyond convenience: it is the project's antidote to
the "works on my machine" class of bugs. The *core* is where logic bugs live; the
twin exercises the core in the same process shape (build state, act, assert) that
the native shell uses, so a regression that breaks the core fails in a lane that
runs everywhere, in seconds.

```bash
cargo run --example mock_text_editor        # headless, default features
cargo run --features gtk-backend --example gui_text_editor    # real window (Linux)
```

## The lessons

This example was revised twice in response to structured reviews (recorded in its
remediation backlog items), and the lessons generalize to every application:

1. **Extract the core early.** The first version had file logic inlined in the shell;
   the review asked for its extraction (`N-03`/`N-04` → `B-186`), and every later
   improvement — transactional open, dirty guards, the headless twin — became cheap
   because the core existed.
2. **Never route application messages through the display.** Raw tokens
   (`UNDO`, `SQR`) once leaked into the calculator's display; messages belong in a
   status area, and state belongs in a core you can test.
3. **One exit path.** Menu Exit and the window close button converge on a single
   `should_exit` flag; two exit paths become two shutdown behaviors.
4. **Defer, then act.** Keep the event handler pure translation; apply side effects
   after the pass.
5. **Record the debt.** The missing confirm dialog on New and Open is *documented*,
   not forgotten. Your applications deserve a small "known gaps" list kept somewhere
   real — the project uses its backlog.

If you build one application while reading this book, build this shape: a core with
tests, a shell with widgets, a twin with scenarios.

## Summary

- Applications converge on core + shell + twin: a pure-Rust model (no library
  dependency), a thin native entry point, and a headless walkthrough.
- `Document` shows the core conventions: `Result<_, String>` errors, three-way save
  semantics, derived dirty state, transactional open, bounded snapshot history, and
  find/replace expressed as offsets and counts.
- The shell builds the UI declaratively (`ui.render`), wires menus imperatively,
  registers a layout root instead of hand-rolling resize plumbing, and keeps one
  exit flag.
- Event handlers translate and defer; actions apply after the pass, against the core.
- Undo/redo, find & replace, and the recent-files list (the `APP-001` polish pack)
  added no new widgets: history, search, and persistence are *core rules*, and the
  shell only presents them — one create-once prompt window and one picker window.
- `mock_text_editor` exercises the core headlessly with PASS/FAIL scenarios — the
  repository's standard twin.
- Real revisions produced the design: extraction, status feedback, and a documented
  gap (confirm dialogs) rather than silent debt.

## Try it

1. Run both entry points and compare the experiences:

```bash
cargo run --example mock_text_editor
cargo run --features gtk-backend --example gui_text_editor   # or windows-backend
```

2. Add a "word count" feature the core way: a `word_count()` method on `Document`
   with a unit test, then a status-line display in the shell. Notice how little of
   the work happens in the shell.
3. Deliberately break the dirty rule (`set_text` marks dirty unconditionally), run
   `cargo test`, and confirm the core tests catch it without a GUI. Restore.

*Sources:* `apps/native-gui-examples/examples/common/text_editor_core.rs`, `apps/native-gui-examples/examples/gui_text_editor.rs`,
`apps/native-gui-examples/examples/mock_text_editor.rs`, `crates/native-gui-core/src/declarative.rs` (introduction),
`crates/native-gui-core/src/toolbar.rs`, `crates/native-gui-core/src/artprov.rs`,
`crates/native-gui-core/src/events.rs` (`ToolActivated`),
`crates/native-gui-core/src/widgets.rs` (`FileChooserMode`),
`crates/native-gui-core/src/ui.rs` (`compute_layout`), `crates/native-gui-gtk/src/lib.rs`,
`crates/native-gui/tests/gtk_contracts.rs`, `docs/backlog.md` (`B-727`).

**Next:** [Chapter 7 — App Bootstrap and Typed Routing](ch-07-app-bootstrap-and-routing.md) →
