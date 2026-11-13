# Chapter 16 — Persistence and Settings

![Chapter 16 Illustration](../media/ch16-1792461630135-bb5c73b5.jpg)

> **The Veiled Reckoning**  
> *In an immense vaulted library where loose manuscripts flutter down an iron spiral staircase, a scholar holds her lantern before an antique mirror. But the reflection looking back is not her present self; it is a stern matriarch pointing an accusing finger across time. The Latin inscription below reminds all who enter: "The veil is torn. The reckoning comes."*
>
> **The Engineering Reality**  
> Every app eventually faces its own reckoning: when it closes, does it remember? This chapter covers where your app's files belong on each platform (`app_data_dir`), the four-part save pattern this repository learned the hard way — versioned files, atomic writes, saving in the background, and telling the user what happened — and how to bring back window positions and preferences on the next launch.

An application that forgets everything between launches is a prototype. Real
applications persist documents, preferences, window state, and history — and they do
it without corrupting files on crash, without writing into whatever directory the
user happened to launch from, and without lying to users about what was saved. This
chapter covers the library's persistence surface (`app_data_dir`), the durable-save
patterns this repository settled on across four applications, and how preferences
apps are structured.

The core window-geometry JSON helpers are optional: enable the `serde` feature on
the `native-gui` crate to use them. The default `full` feature keeps the geometry types and display
clamping but does not compile in Serde or the JSON save/load helpers.

**In this chapter:**

- Where application data belongs: `Ui::app_data_dir()` and why CWD-relative paths
  are a bug.
- The durable-save pattern: schema versions, atomic writes, debounced background
  writes, surfaced errors.
- Case studies: the todo board's board file and the file manager's bookmarks.
- Remembering window size and position with `window_state`.
- Settings UIs: the preferences example pattern.
- What to persist, what not to, and how to migrate when schemas change.

## Where data belongs: `app_data_dir()`

The single most common persistence bug in desktop development is writing relative
paths. Your app runs from a terminal in `~/src`, from a launcher in `/`, or from a
test runner in a temp dir — and suddenly `kanban_tasks.json` is in three places and
the "where did my data go?" reports begin.

The backend answers that question with `Backend::data_dir()` and the `Ui`-level
convenience:

```rust
let dir = ui.app_data_dir()?;            // PathBuf
let mine = dir.join("my-company").join("my-app");
std::fs::create_dir_all(&mine).ok();
let board_file = mine.join("board.json");
```

- **GTK** resolves the XDG data home via `glib::user_data_dir()` (usually
  `~/.local/share`).
- **Win32** uses `%APPDATA%` (the roaming profile folder), falling back to the temp
  directory if it is unset.
- **Cocoa** uses `~/Library/Application Support`.
- **Web** returns a virtual `/local-storage` path, and **TUI** uses the temp
  directory, so check before you rely on either for durable files.
- **Mock** uses the system temp directory — which is precisely what lets headless
  tests exercise persistence without touching a user's profile, and why the
  functional test for this API asserts the temp-dir behavior
  (`functional_app_data_dir_is_temp_dir_on_mock`).

Two habits from the repository's conventions: namespace under a vendor directory
(the examples use `native-gui/<app>/`) rather than dumping into the root, and let the platform
choose the root — never invent one.

> **Platform note.** The returned directory is not guaranteed to exist on every
> lane; create it (`create_dir_all`) before writing. Failures to create are worth a
> status-line message, not a panic — the app still runs.

## The durable-save pattern

The todo board (`apps/native-gui-examples/examples/common/todo_board.rs`) went through a real hardening
pass (review items `B-020`, `B-016`) and emerged with a four-part pattern
that every other application in the repository now approximates. Adopt all four
parts; each one exists because its absence caused a real defect.

```mermaid
flowchart TD
    subgraph APP["Application State (Dirty Document or Window Bounds)"]
        STATE["In-Memory State\n(tasks.json, window_geometry)"]
    end

    subgraph DURABLE["Atomic Durable Save Pattern"]
        TMP["1. Write to Temp File\n(kanban_tasks.json.tmp)"]
        FLUSH["2. Optional: sync_all\n(force bytes to disk)"]
        RENAME["3. Atomic Rename\n(std::fs::rename tmp -> target)"]
        TMP --> FLUSH
        FLUSH --> RENAME
    end

    subgraph STORAGE["Platform Application Data Directory"]
        DIR["app_data_dir()\nWin32: %APPDATA%\nLinux: XDG data home\nmacOS: ~/Library/Application Support\nMock: std::env::temp_dir()"]
    end

    STATE --> TMP
    RENAME --> DIR
```
*Figure 16.1: The Atomic Durable Save Pipeline: isolating in-progress writes in a temporary file and atomically replacing production targets in platform-canonical directories.*

### 1. Version the schema, and gate on it

```rust
#[derive(Serialize, Deserialize)]
struct AppState {
    version: u32,          // bumped whenever the format changes
    columns: Vec<Column>,
    // ...
}

fn load(path: &Path) -> Result<AppState, String> {
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let state: AppState = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    if state.version != CURRENT_VERSION {
        return Err(format!("unsupported board file version {}", state.version));
    }
    Ok(state)
}
```

A **foreign version is rejected explicitly**, with a message the UI can show. The
headless twin asserts this rejection — the mock walkthrough includes a
"foreign version rejected" scenario, because "what happens when the file is from a
newer build" is a question that deserves a test, not a shrug. Migration hooks are
the next step when a second version exists (the book keeps its own lesson: never
invent a migration for a schema that has never changed).

### 2. Write atomically

```rust
fn save_to(path: &Path, state: &AppState) -> Result<(), String> {
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::to_string_pretty(state).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, path).map_err(|e| e.to_string())?;   // atomic on the same volume
    Ok(())
}
```

Write-temp-then-rename means a crash mid-save leaves the *old* file intact, never a
half-written one. (The todo board stops there. For a power cut, rather than an app
crash, call `File::sync_all` on the temp file before the rename, as the HTTP
inspector example does; that forces the bytes onto the disk first.) The file manager's bookmarks module (`file_manager_bookmarks.rs`)
implements the same shape — versioned JSON, temp+rename, parent directories created —
because two independent implementations reaching for the same pattern is how it
became the repository's convention.

### 3. Save off the UI thread, debounced

The todo board's shell loop:

- On any data change, mark `dirty` and record a timestamp.
- When the board has been idle for **500 ms** (`ui.wait_event()` blocks with a
  timeout-triggered check — no busy sleep), hand a *snapshot* to a background
  thread.
- The worker serializes and writes; **it never touches widgets.**
- Failures come back as values and surface in the **status line** — not
  `eprintln!`, not silence.

This is Chapter 15's debounce pattern in production: idle cost is zero, saves are
atomic, and the UI thread never blocks on the filesystem. The earlier version saved
per frame; the review flagged it (below), and the difference is visible in any file
monitor.

### 4. Surface every outcome

Save success, save failure, and load failure each produce a user-visible status
message. Users trust applications that tell the truth about their data. `println!`
does not count — it goes to a console most users will never see (a lesson literally
recorded in the notepad review, `N-06`).

## Case studies in this repository

### The todo board

`apps/native-gui-examples/examples/common/todo_board.rs` + `gui_todo_board.rs` persist a kanban board to
`<data_dir>/native-gui/todo-board/kanban_tasks.json`. The headless twin
(`mock_todo_board`) covers the full round trip *and* the failure paths, including
save-error surfacing (`B-020`'s first draft of this pattern) and idle-render zero
writes (`B-016`). Read it as one file when you implement autosave; it is the
smallest complete example of all four parts above.

### The file manager's bookmarks

`apps/native-gui-examples/examples/common/file_manager_bookmarks.rs` persists a bookmark list — a much
smaller document, but with a domain-specific validation step worth copying: on load,
entries whose directories no longer exist are filtered, and `add` skips duplicates.
**Persistence and validation belong together**: a file on disk is an input like any
other, and inputs deserve validation before entering your core. The module has unit
tests for the round trip, the foreign-version rejection, and the validation rules —
no GUI required.

### Preferences

The preferences example pair (`gui_preferences` + `mock_preferences`) shows the
settings-app shape: a form of controls (checkbox for a mode, inputs for values,
combo for a choice), a `Signal` or struct holding the settings, apply-on-change or
explicit Save, and persistence through the same versioned-JSON pattern. The
architectural point: **settings are core state**, not widget state — the widgets
render the settings, the settings load/save independently, and the headless twin
proves the round trip. If your settings live only in widget values, you cannot test
them and you cannot migrate them.

| Windows · Win32 | macOS · Cocoa | Linux · GTK4 |
|:---:|:---:|:---:|
| [![Preferences settings dialog on Windows Win32](../../docs/screenshots/windows/apps/gui_preferences.png)](../../docs/screenshots/windows/apps/gui_preferences.png)<br><sub>Win32 Native</sub> | [![Preferences settings dialog on macOS Cocoa](../../docs/screenshots/macos/apps/gui_preferences.png)](../../docs/screenshots/macos/apps/gui_preferences.png)<br><sub>Cocoa AppKit</sub> | [![Preferences settings dialog on Linux GTK4](../../docs/screenshots/linux/apps/gui_preferences.png)](../../docs/screenshots/linux/apps/gui_preferences.png)<br><sub>GTK4 Adwaita</sub> |

*Figure 16.2: Tabbed preferences dialog in initial unvalidated launch state across the desktop triad (Windows Win32, macOS Cocoa, Linux GTK4; Web and TUI omitted) (gui_preferences). On each platform, the General page's checkboxes, settings controls, and file-path status are laid out cleanly above the footer actions without overprinting.*

| Windows · Win32 | macOS · Cocoa | Linux · GTK4 |
|:---:|:---:|:---:|
| [![Multi-page setup wizard on Windows Win32](../../docs/screenshots/windows/apps/gui_wizard.png)](../../docs/screenshots/windows/apps/gui_wizard.png)<br><sub>Win32 Native</sub> | [![Multi-page setup wizard on macOS Cocoa](../../docs/screenshots/macos/apps/gui_wizard.png)](../../docs/screenshots/macos/apps/gui_wizard.png)<br><sub>Cocoa AppKit</sub> | [![Multi-page setup wizard on Linux GTK4](../../docs/screenshots/linux/apps/gui_wizard.png)](../../docs/screenshots/linux/apps/gui_wizard.png)<br><sub>GTK4 Adwaita</sub> |

*Figure 16.3: Multi-page setup wizard displaying the initial configuration step across Windows Win32, macOS Cocoa, and Linux GTK4; intermediate navigation gates, transitions, and the final review summary are not visible in this first-step state (gui_wizard).*

### Calendar planner

The calendar planner pair (`gui_calendar_planner` + `mock_calendar_planner`)
uses the same separation for user content. `calendar_planner_core.rs` assigns an
immutable numeric id to every appointment, then filters the visible rows by the
ISO date selected through `DatePicker`. Titles are deliberately not identities:
two "Design review" entries can coexist, and a selected row resolves through its
id before edit or delete. The Mock walkthrough proves that behavior as well as
the versioned atomic save/load path. Use the pattern whenever a filtered native
list can contain duplicate labels.

## Remembering the window

Users notice when an app reopens where they left it. The `window_state` module
(CAP-025) gives you the data side of that:

- `WindowGeometry` holds the window's `show_state` (`Normal`, `Maximized`,
  `Minimized`, or `Fullscreen`), its `floating_bounds` (the size and position to
  restore to, even if it closed maximized), an optional `display_id`, and a
  `schema_version`.
- `clamp_to_displays(&requested, &ui.displays()?, titlebar_height)` fixes a saved
  rectangle before you use it. If the monitor it lived on has been unplugged, the
  window is centred on the primary display instead of opening off-screen, and the
  title bar is always kept reachable.
- With the `serde` feature, `get_window_state_path`, `save_window_geometry_to_path`
  (write-temp-then-rename, like everything in this chapter), and
  `load_window_geometry_from_path` (which clamps on load and falls back to a default
  if the file is missing or corrupt) handle the file.

> **Honesty.** At the tracked version `Ui` has setters for size and position but no
> getter for a window's current position or maximized state. You can keep the size
> up to date from `WindowResized` events; the position you restore is the one your
> app last set. Treat the module as the storage-and-safety half of the feature, not
> a full "remember everything" switch.

## What to persist — and what not to

A short, opinionated checklist distilled from the applications' choices:

**Yes:**

- Documents and user-created content (with versioned schema).
- Preferences and last-used options (window size, sort order, theme choice).
- User intent that is expensive to recreate (bookmarks, history, drafts).
- Timestamps/versions enough to reason about migration later.

**No:**

- Derived state your core can recompute (parsed summaries, caches — persist the
  source, rebuild the cache).
- Anything containing secrets in plain files without the platform's credential
  facilities; this library does not ship a keychain yet, and pretending a JSON file
  is one would be misleading.
- Widget internals (scroll offsets are nice-to-have; focus rings are noise).
- Absolute paths to platform-managed resources that may move; store handles or
  re-resolve at launch.

**Migration policy**, for when the day comes: bump `version`, keep a `match` on the
old value with one migration function per step, and add a headless scenario for the
old-format fixture. The cost of migrations is proportional to the number of versions
you *skipped*; migrate one step at a time and the chain stays trivial.

## Disk-backed foundations and non-mutating previews

The CSV workbench foundation (`apps/native-gui-examples/examples/common/csv_editor/`, B-701) separates
bounded buffered source reads from a disk-backed offset index and quota-managed
scratch files. Checked 64-bit offsets, cancellation and observable source changes
have deterministic tests in `apps/native-gui-examples/tests/csv_storage.rs`. The phase-1 parser (B-702)
streams through `csv-core` with bounded preview/sniffing and disk-backed logical
record offsets. You confirm ambiguous delimiter/header choices explicitly;
invalid UTF-8, malformed quoting and oversized fields/records produce located
errors and an incomplete browsing state, not a complete editable import.
`apps/native-gui-examples/tests/csv_parser.rs` covers real-file cases including BOM/newline metadata,
ragged widths, leading zeros, cancellation and page-boundary records.

Phase 2 (B-703) adds `CsvEditorDocument`: it keeps the parsed source immutable,
identifies records with stable `RecordId`s, and overlays changed cells. A
multi-cell transaction validates every target before it changes the model, so an
invalid cell rejects the whole batch. Undo and redo move that transaction as one
unit, and dirty state compares each edited value with its original. Later phases
(B-704–B-708, now closed) added crash-resistant serialization, external
modification protection, and spreadsheet-safe export in
`apps/native-gui-examples/examples/common/csv_editor/persistence.rs`, with tests for large-file limits,
cancellable background jobs, and data integrity. Two cautions keep this honest:
the `gui_csv_editor` shell does not yet call that save path (Chapter 13), and
passing small-budget tests is not, on its own, evidence of huge-file performance.

The batch-renamer application (`apps/native-gui-examples/examples/common/batch_renamer/`, B-714)
pairs preview-first UI with guarded filesystem execution. Its Apply and recovery paths
landed alongside the portable guarded rename foundation (B-739): same-directory
atomic no-replace moves, no-follow directory anchoring, and verified source
identity prevent clobbering unrelated files, keeping the preview separate from
guarded mutations rather than relying on unverified Undo.

## Summary

- Persist under `Ui::app_data_dir()` (XDG data dir, `%APPDATA%`,
  `~/Library/Application Support`, temp dir on Mock);
  never relative paths; namespace and create directories.
- Version schemas; reject foreign versions explicitly; migrate one step at a time
  when versions multiply.
- Write atomically (temp + rename); crash-safety is a property you get from the
  write pattern, not from the filesystem.
- Debounce saves, run them on worker threads with snapshots, and surface every
  outcome in the UI — success, failure, and load errors alike.
- Never overwrite a settings or document file in place: write a temporary file in
  the same folder (`kanban_tasks.json.tmp`), then rename it over the old one. An app
  crash mid-save then leaves the previous file intact; add `sync_all` before the
  rename if you also need to survive a power cut.
- Bookmarks show persistence+validation as a pair; preferences show settings as
  core state; the todo board is the smallest complete autosave.
- Decide deliberately what *not* to persist; derived state and secrets top the
  refusal list.

## Try it

1. Give the counter app a memory: persist the count under `app_data_dir()` with a
   versioned JSON file, load at `build`, save in `finish`. Add a headless twin
   scenario for a corrupt file (write garbage, assert the graceful path).
2. Add a foreign-version fixture to the todo board's twin and watch the rejection
   message flow to the status line.
3. Implement the debounce for your app's autosave: 500 ms idle, snapshot, background
   write, status on failure. Verify with a file-watcher that typing does not produce
   a write per keystroke.
4. Run `cargo test -p native-gui-examples --test csv_document` and trace one multi-cell transaction through
   its stable record IDs, undo, and redo. Then find where `persistence.rs` would
   plug into the shell's Close flow to turn "discard" into "save".

*Sources:* `crates/native-gui-core/src/ui.rs` (`app_data_dir`), `apps/native-gui-examples/examples/common/todo_board.rs`,
`apps/native-gui-examples/examples/common/file_manager_bookmarks.rs`, `apps/native-gui-examples/examples/gui_preferences.rs`,
`apps/native-gui-examples/examples/common/calendar_planner_core.rs`, `apps/native-gui-examples/examples/gui_calendar_planner.rs`,
`apps/native-gui-examples/examples/mock_calendar_planner.rs`, `apps/native-gui-examples/examples/mock_todo_board.rs`,
`apps/native-gui-examples/examples/common/csv_editor/**`, `apps/native-gui-examples/tests/csv_storage.rs`, `apps/native-gui-examples/tests/csv_parser.rs`,
`apps/native-gui-examples/tests/csv_document.rs`, `docs/guides/backend-development.md` (Mock data dir).

**Next:** [Chapter 36 — Packaging, Distribution, and Shipping](ch-36-packaging-and-shipping.md) →
