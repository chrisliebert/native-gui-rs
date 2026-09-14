# Chapter 6 — Anatomy of a Real App: Notepad

Counter apps teach syntax; real apps teach architecture. This chapter dissects the
repository's notepad example — a complete text editor with file open/save, dirty
tracking, menus, and a headless test twin — because it establishes the pattern that
every application in this repository converges on: **a backend-agnostic core, wrapped
by a thin native shell, verified by a headless walkthrough.** You will use this
pattern for the rest of your career with this library, so it is worth studying slowly.

**In this chapter:**

- Why application logic should not know the library exists.
- The `Document` core: fields, operations, and its unit tests.
- The declarative shell: how `gui_notepad` builds its window, toolbar, and menus.
- The event loop: routing text changes, chooser selections, and menu items.
- Dirty tracking, status feedback, and Save As.
- The headless twin: `mock_notepad` and its eight scenarios.
- The lessons the project learned doing this twice (see also `mock_calculator`).

## The shape: core + shell + twin

The repository's application examples — notepad, calculator, todo board, file
manager, paint, photo gallery, and the WYSIWYG builder — all share one structure:

```text
examples/common/<app>_core.rs     pure Rust: state, rules, persistence
examples/gui_<app>.rs             native shell: widgets, events, presentation
examples/mock_<app>.rs            headless walkthrough: exercises the core
```

The core file deliberately has **no `native_gui_rs` dependency**. Look at the header
of `examples/common/notepad_core.rs`:

```rust
//! Backend-agnostic notepad document model (defense review R-01, backlog B-039).
//! Pure Rust — no `native_gui_rs` dependency — so the whole document workflow
//! (open, save, dirty tracking) is unit-testable headlessly.
```

That one sentence encodes an architectural bet with three payoffs:

1. **The rules are tested without a GUI.** Dirty tracking, save semantics, and error
   paths run as ordinary `cargo test` unit tests on every platform, in milliseconds.
2. **The shell stays thin.** `gui_notepad` contains widgets and event translation —
   and almost no logic. When you find a bug in the *rules*, you fix it in one place
   that has tests.
3. **The headless twin is honest.** `mock_notepad` drives the same core through the
   same operations the native app performs, so "it works headlessly" is a statement
   about application behavior, not about widget plumbing.

This is the repository's reification of the AGENTS.md convention: *separate
infrastructure and native concerns from application concerns.* Chapter 23's case
studies show the same skeleton scaled to five-figure line counts.

## The core: `Document`

The notepad core models exactly three pieces of state and the operations the editor
needs. Here is the whole public surface, abridged only in its doc comments:

```rust
pub struct Document {
    path: Option<PathBuf>,   // where it lives, if anywhere
    text: String,            // what it says
    dirty: bool,             // whether it has unsaved changes
}

impl Document {
    pub fn new() -> Self;                       // empty, untitled, clean
    pub fn path(&self) -> Option<&Path>;
    pub fn text(&self) -> &str;
    pub fn is_dirty(&self) -> bool;

    pub fn set_text(&mut self, text: String);   // dirty only on real change
    pub fn new_document(&mut self);             // reset to empty/untitled/clean
    pub fn open(&mut self, path: &Path) -> Result<(), String>;
    pub fn save(&mut self) -> Result<Option<PathBuf>, String>;
    pub fn save_as(&mut self, path: &Path) -> Result<PathBuf, String>;
}
```

Four design decisions in that surface are worth naming, because they recur in every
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

**`set_text` preserves the dirty flag's meaning.** Setting the text to what it
already was does not mark the document dirty. Small rule, real consequence: program
code that echoes widget state back into the model can never flip a clean document to
dirty by accident.

**`open` and `save_as` are transactional enough to matter.** `open` reads first and
only then replaces the document, so a failed read leaves the existing document
untouched — the kind of guarantee a defense review asked for (`N-05`/`N-06` in
`docs/notepad-calculator-defense-analysis.md`), and the kind you should write tests
for.

Those tests exist, in the same file: `new_document_is_empty_and_clean`,
`set_text_marks_dirty_only_on_change`, `save_without_target_returns_none`,
`save_as_writes_and_clears_dirty`, `open_loads_and_clears_dirty`, and more. Eight
tests, no GUI, run everywhere.

## The shell: `gui_notepad`

The native entry point builds a declarative tree using the module's small builder
API — `Window`, `Container`, `FileChooserDialog`, `Button`, `TextArea`, `Label` — and
binds captured ids as it goes:

```rust
let mut app = Window::new("Notepad Clone")
    .bind_id(&mut window_id)
    .bg_color(Color::rgb(240, 240, 240))
    .child(
        Container::vertical()
            .percent_size(1.0, 1.0)
            .child(
                Container::horizontal().padding(8.0).gap(8.0, 8.0)
                    .child(FileChooserDialog::new("Open File...")
                        .bind_id(&mut open_btn).size(120.0, 32.0))
                    .child(Button::new("Save").bind_id(&mut save_btn).size(100.0, 32.0))
                    .child(FileChooserDialog::new("Save As...")
                        .bind_id(&mut save_as_btn).size(120.0, 32.0)),
            )
            .child(TextArea::new("").bind_id(&mut text_area).flex_grow(1.0))
            .child(Label::new("").bind_id(&mut status_label).padding(6.0)),
    );

ui.render(&mut app).expect("failed to render declarative UI");
```

Chapter 8 explains this declarative layer (`src/declarative.rs`) in full — the
`Node` builder, the Taffy style fields exposed as methods (`padding`, `gap`,
`flex_grow`, `percent_size`, `flex_wrap`, alignment), and how `render` lowers the
tree into `Ui::create`/`attach` calls. For this chapter, note what the tree *says*:
a window containing a vertical stack of a toolbar row (three buttons), a growing
text area, and a status label. The layout intent is declarative; the native widgets
underneath are whatever the lane builds.

Next comes the menu bar, built imperatively because menus are not widgets:

```rust
let menu_id = ui.create_menu()?;
let file_menu = ui.add_submenu(menu_id, "File")?;
let mi_new  = ui.add_menu_item(file_menu, "New")?;
let mi_open = ui.add_menu_item(file_menu, "Open")?;
let mi_save = ui.add_menu_item(file_menu, "Save")?;
let mi_save_as = ui.add_menu_item(file_menu, "Save As...")?;
let mi_exit = ui.add_menu_item(file_menu, "Exit")?;
// ... Edit menu: Copy, Paste ...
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

The comment is a small monument to a repeated lesson in this codebase's history:
before `set_layout_root` existed (`B-010`, `B-013`, `B-037`), every example
hand-rolled a `WindowResized` arm plus a manual `compute_layout` call. The pattern
was so common that the library absorbed it. When you find yourself duplicating
plumbing across two applications, that is the moment to file a library item — the
improvement loop from `AGENTS.md`, in action.

### State in the shell

The document lives in an `Rc<RefCell<Document>>` referenced by the closures:

```rust
let doc: Rc<RefCell<notepad_core::Document>> =
    Rc::new(RefCell::new(notepad_core::Document::new()));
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

- **New** — refuse when dirty (status message explains; see the honesty note below),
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

The title doubles as the dirty indicator — `Notepad Clone *` while there are unsaved
changes — and the status label carries every transient message. Both replaced
`println!`/`eprintln!` usage in an earlier revision (`B-034`, `B-035`); a GUI app
should speak through its GUI.

> **Honesty.** The dirty-guard on New/Open *refuses* the action with a status
> message; it does not yet raise a native "discard changes?" confirmation dialog.
> The library's programmatic confirm flow (`Ui::show_confirm_dialog`,
> `UiEvent::DialogResponse`; `B-032`) exists and other examples use it — the notepad
> example predates it and could adopt it. This is exactly the kind of small debt the
> project records rather than hides.

## The headless twin: `mock_notepad`

`examples/mock_notepad.rs` runs with **default features** — no display, no toolkit —
and walks the core through eight scenarios: fresh state, editing, dirty flag
behavior, save-without-target, save-as round-trip, open, failed open leaving the
document intact, and reset. Each scenario prints PASS/FAIL and the process exits
non-zero if any fail, which makes the walkthrough CI-usable as a binary.

The twin matters for a reason beyond convenience: it is the project's antidote to
the "works on my machine" class of bugs. The *core* is where logic bugs live; the
twin exercises the core in the same process shape (build state, act, assert) that
the native shell uses, so a regression that breaks the core fails in a lane that
runs everywhere, in seconds.

```bash
cargo run --example mock_notepad        # headless, default features
cargo run --features gtk-backend --example gui_notepad    # real window (Linux)
```

## The lessons

This example was revised twice in response to structured reviews (the defense
analysis in `docs/notepad-calculator-defense-analysis.md` and its remediation
backlog items), and the lessons generalize to every application:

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
5. **Record the debt.** The missing dirty-confirm dialog is *documented*, not
   forgotten. Your applications deserve a small "known gaps" list kept somewhere
   real — the project uses its backlog.

If you build one application while reading this book, build this shape: a core with
tests, a shell with widgets, a twin with scenarios.

## Summary

- Applications converge on core + shell + twin: a pure-Rust model (no library
  dependency), a thin native entry point, and a headless walkthrough.
- `Document` shows the core conventions: `Result<_, String>` errors, three-way save
  semantics, dirty-only-on-change, transactional open.
- The shell builds the UI declaratively (`ui.render`), wires menus imperatively,
  registers a layout root instead of hand-rolling resize plumbing, and keeps one
  exit flag.
- Event handlers translate and defer; actions apply after the pass, against the core.
- `mock_notepad` exercises the core headlessly with PASS/FAIL scenarios — the
  repository's standard twin.
- Real revisions produced the design: extraction, status feedback, and a documented
  gap (confirm dialogs) rather than silent debt.

## Try it

1. Run both entry points and compare the experiences:

```bash
cargo run --example mock_notepad
cargo run --features gtk-backend --example gui_notepad   # or windows-backend
```

2. Add a "word count" feature the core way: a `word_count()` method on `Document`
   with a unit test, then a status-line display in the shell. Notice how little of
   the work happens in the shell.
3. Deliberately break the dirty rule (`set_text` marks dirty unconditionally), run
   `cargo test`, and confirm the core tests catch it without a GUI. Restore.

*Sources:* `examples/common/notepad_core.rs`, `examples/gui_notepad.rs`,
`examples/mock_notepad.rs`, `src/declarative.rs` (introduction),
`docs/notepad-calculator-defense-analysis.md`.

**Next:** [Chapter 7 — App Bootstrap and Typed Routing](ch-07-app-bootstrap-and-routing.md) →
