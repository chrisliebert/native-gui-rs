# macOS (Cocoa) Backend

The single maintained document for the macOS backend: requirements, detailed
design (with implementation status), test plan, contributor runbook, and the
sponsorship bounty.

> **Consolidated 2026-09-18** from `docs/macos-requirements.md`,
> `docs/macos-detailed-design.md`, `docs/macos-test-plan.md`,
> `docs/macos-contributor-runbook.md`, and `docs/macos-bounty.md`; the
> pre-merge files remain in git history.

## Requirements

Canonical v1.0 requirements and user stories live in `prd.md` (`GH-005`); this document details the Cocoa backend specifically.

### Overview
The macOS backend will provide native desktop GUI rendering for `native-gui-rs` applications running on macOS. It uses the `cocoa` and `objc` crates to interface with AppKit. This AppKit backend is distinct from the future iOS UIKit backend: shared Rust widget semantics may transfer, but scene lifecycle, packaging, resource handles, and device adaptation are governed by the [mobile platform plan](mobile-platform-five-year-plan.md), not this document.

### Functional Requirements
1. **Window Management:** Create, show, and handle events for native macOS windows (`NSWindow`).
2. **Widget Parity:** Support all `WidgetKind` variants defined in the shared API (Labels, Buttons, TextInputs, etc.) using AppKit equivalents (`NSTextField`, `NSButton`, etc.).
3. **Event Loop:** Implement `UiEvent` polling and dispatching via the `NSApplication` run loop.
4. **Layout:** Translate shared container layouts (vertical/horizontal) into macOS coordinate layouts.
5. **Dialogs:** Implement `FileChooserDialog` using `NSOpenPanel` and `AlertDialog` using `NSAlert`.
6. **Clipboard:** Implement clipboard operations using `NSPasteboard`.

### Non-Functional Requirements
1. **Performance:** UI rendering and event handling must not block the main thread unnecessarily.
2. **Safety:** Encapsulate unsafe Objective-C message passing within safe Rust abstractions.

## Detailed Design

### Architecture

The macOS backend will implement the `Backend` trait defined in `crate::ui::Backend`.

#### Core Structures
- `MacosBackend`: The main state struct holding the `NSApplication` reference, active widgets, and event queues.
- `NativeWidget`: An enum mapping `WidgetKind` to the underlying Objective-C `id` (e.g., `NSWindow`, `NSButton`, `NSTextField`).

#### Initialization
```rust
impl Backend for MacosBackend {
    fn new() -> Result<Self, crate::error::Error> {
        // Initialize NSApplication
        // Set up event queue
    }
    // ...
}
```

#### Event Handling
The backend will use `nextEventMatchingMask` on `NSApplication` to poll events non-blockingly, translating native events (mouse down, key down, window resize) into `crate::events::UiEvent`.

#### Widget Mapping
| `WidgetKind` | AppKit Control |
|---|---|
| `Window` | `NSWindow` |
| `Button` | `NSButton` (PushStyle) |
| `Label` | `NSTextField` (LabelStyle) |
| `TextInput` | `NSTextField` |
| `TextArea` | `NSTextView` |
| `Checkbox` | `NSButton` (SwitchStyle) |
| `RadioButton`| `NSButton` (RadioStyle) |
| `ComboBox` | `NSComboBox` |

#### Layout System
macOS uses a bottom-left coordinate system natively. The backend will need to flip Y-coordinates when translating from the library's top-left coordinate system, or use `isFlipped` in custom `NSView` subclasses.

### Implementation status (2026-09-12)

The core milestone (backlog B-178) replaced the earlier free-function stub with
`MacosBackend`, a real `Backend` implementation in `src/backend/macos_cocoa.rs`:

- Widget creation for `Window` (`NSWindow`), `Container` (`NSView`),
  `Button`/`Checkbox`/`RadioButton` (`NSButton`), and `Label`/`TextInput`
  (`NSTextField`, label styled non-editable/non-bezeled).
- Lifecycle: `add_child`/`reparent`, `show`/`hide`/`remove`, `set_text`,
  `set_checked`, `set_enabled`, `set_size`, `set_position`, `set_tooltip`,
  `activate`, `data_dir`, and queue-backed `poll_event`/`wait_event` that pumps
  pending AppKit events through `sendEvent:`.
- Coordinates: each widget stores its desired top-left frame relative to its
  parent; the backend converts with `y_bottom = parent_height - y - height`.
- Not-yet-mapped operations return structured errors (`GuiError::Backend` with a
  `docs/backlog.md` pointer, or `GuiError::UnsupportedWidget` for kind guards)
  instead of silently no-op'ing.
- The backend is opt-in behind the `cocoa-backend` feature, matching the
  GTK/Win32 gating model (`src/backend/mod.rs`).

B-179 added native input translation and the menu/dialog/clipboard surface:
runtime-declared Objective-C classes (`NGRSActionTarget`, `NGRSWindowDelegate`)
push `Clicked`/`MenuItemSelected`/`WindowClosed`/`WindowResized` into a
main-thread event queue drained by the pump; menus map to `NSMenu` (the attached
menu becomes the app menu bar through `NSApp.setMainMenu_`) with key-equivalent
shortcut parsing; `show_confirm_dialog` uses app-modal `NSAlert.runModal`; the
clipboard uses `NSPasteboard`.

B-190 added the basic-control catalog (Slider, SpinBox, Separator, GroupBox,
ProgressBar, TextArea, ComboBox, Tabs, Image, DatePicker, LinkLabel) with real
AppKit controls and their setters, including tab pages from attached children
and a link registry feeding `LinkActivated`.

B-191 added the dialog/canvas catalog: `SplitPane` (`NSSplitView`, with
`set_container_direction` driving `NSSplitView.vertical`), `FileChooserDialog`
(a native button that runs an app-modal `NSOpenPanel` and reports the chosen
path as `SelectionChanged`), `AlertDialog` (a native button that shows the
registered message as an `NSAlert` with an `NSAlertStyle` per level;
`set_alert_level` updates the severity and `set_text` keeps the message in
sync), and `Canvas` (an `NGRSCanvasView` ObjC subclass registered at runtime;
`isFlipped` gives top-left scene coordinates and `drawRect:` replays
`CanvasScene` Rect/Line/Text/Image primitives with
`NSBezierPath`/`NSColor`/`NSString`/`NSImage`; `set_canvas_scene` stores the
scene and requests a redraw). `set_background_color` paints through a
layer-backed view, and `VulkanCanvas` returns a structured `UnsupportedWidget`
because macOS has no portable Vulkan equivalent.

Remaining work: the live macOS smoke for B-200 (the selector-sensitive
`NSTableView`/`NSOutlineView` collection bridge — ListView, TreeView,
DataList, DataGrid and their setters — is implemented, but only the smoke
proves the data-source selector wiring), B-181 (parity evidence,
`platform_backend.rs` macOS arm, docs/support matrix), and B-189 (context
menus). B-177 resolved the clippy lane; the legacy `cocoa`/`objc` stack stays
with a module-scoped `#![allow(deprecated)]`.

### Session status (2026-09-17/19)

The examples lane is live and the screenshot lane is being repaired:

- **B-440 (DONE)**: `examples/common/platform_backend.rs` gained the macOS arm
  (`NativeBackend = MacosBackend`, `make_backend`, `Ui::run_until_closed` pump);
  54 example/bin files carry the `all(target_os = "macos", feature = "cocoa-backend")`
  guard and `gui_paint` has a macOS `main`. Verified on a real Mac (macOS 26.6.2,
  rustc 1.94.0): `cargo build --features cocoa-backend --examples` exit 0 and the
  macOS lib tests pass.
- **Screenshot lane**: 49 macOS captures were committed from an early
  (pre-hardening) run; B-446 re-cropped the 31 sound frames in place.
  `scripts/capture_macos_screenshots.sh` now resolves the real `CGWindowID`
  (JXA), captures `-l<cgid>` with a validated region fallback, and rejects any
  PNG whose size does not match the window bounds (B-448).
- **Invalid captures quarantined (2026-09-19, B-480)**: the 18 cells that were
  still whole-desktop grabs or the wrong/leftover window - including one frame
  that exposed the operator's desktop, editor, and agent chat - were deleted
  from `docs/screenshots/macos/` after review; the manifest/gallery regenerated
  to 31/56. The cropped, window-scoped 31 remain. B-447/B-448 own the
  re-captures; restore cells only through a validated, privacy-swept capture.
- **Event-pump hang fixed (2026-09-19, B-479)**: `pump_native_events` fetched
  events with `dequeue: NO`, so the pump re-served the first queued event
  forever and the app froze on its first interaction - the reported "window
  cannot be closed". Now `dequeue: YES`; needs the Phase 2 close smoke on a Mac
  to confirm and close the row.
- **Clippy-1.98 drift repaired (2026-09-19)**: the Cocoa cross lane
  (`cargo clippy --target aarch64-apple-darwin --all-targets --features cocoa-backend -- -D warnings`)
  was red on rustc 1.98.0 with `chunks_exact_to_as_chunks`, `question_mark`,
  `manual_checked_division`, and `collapsible_if` denials in shared code and the
  macOS-gated example arms; all were fixed mechanically and **the host and Cocoa
  clippy lanes both exit 0 again** (re-verified on this host). The GTK-feature
  denials tracked by B-469 remain.
- **Open runtime rows**: B-200 (table-bridge smoke), B-392 (Cocoa `Toolbar` -
  still a structured `UnsupportedWidget("toolbar")` until it lands), B-189
  (context menu: `attach_context_menu` is implemented as of 2026-09-19, awaiting
  the runtime smoke), B-442 (autoclose hooks), B-443 (verification evidence),
  B-444 (CI lane), B-466 (Cocoa dynamic-menu half landed 2026-09-19, GTK half +
  runtime evidence pending), B-479 (close smoke).
- **Off-Mac verification (B-452 resolved 2026-09-18)**: the `--lib`, `--examples`,
  and `--tests` cross-checks all run from Windows/Linux hosts; Criterion moved
  behind the optional `bench` feature, so example/test graphs no longer need a
  Darwin `cc`. Linking, AppKit runtime behavior, and screenshots still need a Mac.
- **B-463/B-336 (DONE 2026-09-19)**: the Cocoa headless unit suite is now
  CI-runnable. `src/backend/macos_cocoa.rs` carries 22 `#[cfg(test)]` tests
  (6 pre-existing + 16 added across B-463 and B-466) exercising AppKit-free
  logic paths - kind guards (`ensure_property`, including the
  `VulkanCanvas`/`ColorDialog`/`FontDialog`/`Toolbar` create-path refusals),
  the `not_implemented` seams (`draw_demo_cube`,
  `get_vulkan_canvas_handle`; `attach_context_menu` left this list when it was
  implemented in B-189), the capability-error drivers (`ImageFit::Cover`,
  data-grid frozen panes and cell selection), shortcut/event mapping,
  role/theme/art/image mappings, and geometry helpers - with no
  `NSApplication`, display, or run loop. A dedicated `cocoa-l2` job in
  `.github/workflows/ci.yml` runs
  `cargo test --features cocoa-backend --lib backend::macos_cocoa::tests` on
  `macos-latest`. Verified on this Mac (rustc 1.94): 243 lib tests pass, the
  Cocoa clippy lane exits 0, and MATRIX-007 moves from L0 to L0-L1.
- **Session discipline**: the [Mac Session Protocol](#mac-session-protocol-agent-playbook)
  above was added after this review - the failures it prevents (committed
  credentials, repo-root scratch scripts, `done` rows without runtime evidence,
  desktop-grab captures) all trace to sessions run without it.

## Test Plan

### Overview
This test plan outlines the verification strategy for the `native-gui-rs` macOS backend, ensuring functional parity with the existing GTK and Win32 backends.

### 1. Unit Testing
- **Widget Spec Translation:** Verify that `WidgetSpec` properties (e.g., bounds, text, state) correctly translate to Objective-C method calls.
- **Coordinate Conversion:** Test the math used to flip top-left coordinates into macOS bottom-left coordinates.
- **Trait Implementation:** Ensure `MacosBackend` properly implements all methods of the `Backend` trait, returning `Error::Unsupported` for features not yet implemented rather than panicking.

### 2. Functional Testing (Manual / Semi-Automated)
- **App Launch:** Run `cargo run --example gui_multi_widget --features cocoa-backend` on a macOS machine and verify that all widgets render correctly.
- **Event Dispatching:** Ensure that clicks, text inputs, and window resize events trigger the appropriate `UiEvent`s.
- **Dialogs:** Trigger `FileChooserDialog` and `AlertDialog` and verify they present natively and return correct results.
- **Clipboard:** Verify copy/paste interoperability between the native macOS clipboard and the application's data grids.

## Mac Session Protocol (agent playbook)

> Added 2026-09-19 after reviewing the first full on-Mac sessions. **Follow it
> verbatim; it replaces ad-hoc judgment calls.** The [Contributor
> Runbook](#contributor-runbook) below stays the reference detail for any step
> named here.

### Why this exists

Failures the protocol is designed to prevent, all observed in 2026-09-17..19
sessions:

- a committed API key (`.vscode/settings.json`), one-off `fix_*.py` /
  `cleanup.py` scripts at the repo root, a temp probe under `scripts/`, and a
  commit whose only job was deleting build artifacts committed under a mangled
  Windows path;
- commit messages `mac`, `zoo`, `cleanup` with no scope, evidence, or row id;
- backlog rows moved to `done` on compile-only evidence while the acceptance
  smoke that proves them had never run;
- 49 whole-display captures committed as "screenshots" — one exposing the
  operator's desktop, editor, and agent chat — still counted as *captured* in
  the manifest until this review (18 invalid cells were removed 2026-09-19,
  B-480);
- a window that could not be closed: the AppKit pump fetched events with
  `dequeue: NO`, so `pump_native_events` re-served the first queued event
  forever and the app froze on its first interaction (fixed 2026-09-19, B-479;
  verification is Phase 2 below).

### Prime directives (no exceptions)

1. **No secrets, ever.** Credentials live in the OS keychain or untracked local
   config. If one is ever committed: stop, report it, rotate the credential,
   and file a row for history cleanup — never bury it in a later commit.
2. **No junk.** Never commit `target/`, build artifacts, `*.log`, editor/tool
   config, one-off scripts, or temp probes. Scratch work lives under the
   git-ignored `target/` and dies with the session.
3. **Conventional commits only.** `feat(cocoa): …`, `fix(cocoa): …`,
   `test(cocoa): …`, `docs(macos): …`; one logical change per commit; name the
   backlog row (`B-nnn`). "mac", "zoo", "cleanup", "wip" are not commit
   messages.
4. **Evidence or it didn't happen.** Every row you claim gets the exact
   command, exit status, artifact path, and environment (`sw_vers`,
   `rustc -vV`, display scale). Compile-only, unit, runtime, and screenshot
   evidence are separate tiers — never promote one to another.
5. **A row moves to `done` only when the native smoke in its acceptance
   criteria ran and passed on the Mac.** Missing the smoke? Keep the row open
   and state exactly what remains.
6. **Captures are window-scoped and privacy-swept.** If a capture shows the
   desktop, Dock, menu bar, another app, or any tool window, delete it and fix
   the run — do not commit it, do not "crop it later".
7. **Shared code stays green.** Host `cargo test` and `cargo check --examples`
   pass before every commit; never change shared semantics from the macOS lane.
8. **One example process at a time.** Quit or kill each example before
   launching the next; never leave a previous window in a new capture.
9. **When blocked, file and stop.** Reproduce once, capture the failure
   evidence (log, `sample`, screenshot), annotate the row, and stop — do not
   loop blindly.

### Phase 0 — Hygiene gate (start of every session)

```bash
git pull --ff-only
git status --short      # expect only files you intend to touch
sw_vers && rustc -vV
git log --oneline -5
```

Stop and investigate if `git status` shows changes you did not create (another
session may be active — the repository is explicitly multi-agent). Never
`git add -A`; stage files explicitly.

### Phase 1 — Baseline lanes (must pass before any Mac-only claim)

```bash
cargo test
cargo check --examples
cargo test --features cocoa-backend
cargo check --target aarch64-apple-darwin --lib --features cocoa-backend
python3 scripts/check_backlog.py
```

Record every exit code. A red lane stops the session until it is understood or
filed as its own row; do not stack new work on a red baseline.

### Phase 2 — Window lifecycle smoke (the close test; B-479)

The gate that proves the event pump and close path — run it **first**, before
any widget or capture work:

1. `cargo run --features cocoa-backend --example gui_widget_button`
2. Wait for the window, click `Press`; the shared handler/log must show the
   `Clicked` event.
3. Click the red close button (and separately test ⌘W). **Acceptance: the
   window closes and the process exits within 5 seconds.**
4. If it does not exit: `sample <pid> 5 -file target/pump-hang.txt`, attach the
   sample path to B-479, and stop — that is a pump/lifecycle defect, not a
   widget defect.
5. Repeat once with ⌘Q, and once with the window behind another app.

If window #1 cannot be closed, nothing later in the session is trustworthy.

### Phase 3 — Control and collection smokes

Run one process at a time; record one line per scenario as
`kind, action, expected event, observed event, pass/fail`.

- **Core controls** (runbook §4): labels, checked/enabled state, text edit and
  Return; note the exact `UiEvent` sequence.
- **Collections** (runbook §5 table-bridge checklist): populated rows,
  selection, activation, multi-selection, row drag/drop; a blank table or a
  missing delegate callback is a failure even if the process stays alive.
- **Dialogs, menus, clipboard**: success *and* cancel paths.
- **Canvas/image**: paint after resize and replacement — a stored scene is not
  paint evidence.

### Phase 4 — Capture lane (only after Phases 1–3 pass)

```bash
bash scripts/capture_macos_screenshots.sh --category widgets
python3 scripts/update_screenshot_gallery.py --verify
```

- The script validates every PNG against the window bounds; a `[fail]` line is
  a defect to file — never crop or accept the file.
- Before committing, sweep every new PNG for desktop/Dock/editor
  contamination, wrong or leftover windows, personal paths, clipped text, blank
  panes, and missing native affordances.
- The 18 invalid cells removed on 2026-09-19 are owned by B-447/B-448/B-480;
  restore them only through a validated capture.
- Never commit a capture whose PNG failed validation or whose frame you have
  not looked at.

### Phase 5 — Evidence, closure, handoff

Append this to each touched row's `Notes / Result` and to the session log:

```text
On-Mac evidence (<date>, macOS <ver>, rustc <ver>, <display> @ <scale>x):
- Baseline: PASS (`cargo test`, `cargo check --examples`, cocoa unit suite)
- Runtime: PASS/FAIL; scenario names; exact events observed; close/exit behavior
- Screenshots: PASS/FAIL; artifact paths; gallery verify result
- Unverified: <exact remaining lanes>
```

Finish with `python3 scripts/check_backlog.py`, `python3 scripts/check_claims.py`,
conventional commit(s) that stage only your files, and an update of the session
status block in this document if the lane state changed.

### Forbidden actions (scan before every commit)

- `git add -A` / `git add .`
- committing `target/`, `*.log`, `.DS_Store`, editor/tool config, scratch
  scripts, or temp probes
- commit messages without a type, scope, and row id
- marking a macOS row `done` without a runtime smoke; describing a compile
  check as "verified on macOS"
- committing whole-display or wrong-window captures, or any image with personal
  content
- leaving example processes running at the end of a session
  (`pgrep -fl target/debug/examples` must be empty)
- storing credentials anywhere inside the repository

### Failure triage (first command per symptom)

| Symptom | First move |
|---|---|
| Window will not close / app unresponsive after first interaction | `sample <pid> 5 -file target/pump-hang.txt`; check the pump's `dequeue:` argument (B-479) |
| Process hangs after the last window closes | runbook §8; inspect delegate teardown and retained targets |
| Capture is a desktop grab | check the script is the hardened revision; never crop a new capture (B-448) |
| Example never raises its window | read its log under `docs/screenshots/logs/`; apply/verify the B-442 autoclose hooks |
| A row looks "done" but has only compile evidence | re-run Phase 2/3 for that row; reopen it |

## Contributor Runbook

This is the execution plan for a contributor with access to a real macOS host. It is intentionally operational: run the lanes in order, capture evidence before closing a Cocoa backlog row, and keep compile-only results separate from AppKit runtime results. Together with the [Mac Session Protocol](#mac-session-protocol-agent-playbook) above, it forms the complete Mac execution plan.

### Session kickoff (run from Terminal.app)

The macOS editor has been unreliable; everything below works from a plain
terminal. Start with:

```bash
git pull --ff-only
git status --short
python3 scripts/check_backlog.py
cargo build --features cocoa-backend --examples
cargo test --features cocoa-backend
python3 scripts/update_screenshot_gallery.py --verify
```

Record the environment at the top of the evidence log:

```bash
sw_vers
xcodebuild -version
rustc -vV
system_profiler SPDisplaysDataType | grep Resolution
```

Then work the sections below in order and follow the backlog closure protocol
in section 7.

### 1. Host Setup

Use a supported macOS runner or development Mac with:

- Xcode Command Line Tools, including `cc`, `clang`, and the macOS SDK.
- A stable Rust toolchain with the `aarch64-apple-darwin` target. Add `x86_64-apple-darwin` only when Intel coverage is required.
- `cargo-nextest` for the CI-equivalent test command.
- Image capture tools available to the repository script (`screencapture` is the normal macOS path).
- A logged-in graphical session. Cocoa runtime and screenshot checks are not headless compile checks.

Initial setup:

```bash
xcode-select --install
rustup show
rustup target add aarch64-apple-darwin
cargo install cargo-nextest --locked
xcodebuild -version
clang --version
```

Do not start by installing a replacement Rust or Objective-C binding stack. The current backend uses the legacy `cocoa`/`objc` crates; an `objc2` migration is a separate decision and must not be mixed into a parity smoke.

### 2. Establish A Clean Baseline

From a fresh checkout or a clean worktree:

```bash
git status --short
python scripts/check_backlog.py
python scripts/check_book.py
cargo test
cargo check --examples
```

Record the commit, macOS version, Xcode version, Rust version, and display scale in the evidence log. Do not attribute pre-existing failures to the Cocoa change under test.

### 3. Cross-Target Compile Lane

Run the compile-only checks before opening a native window:

```bash
cargo check --target aarch64-apple-darwin --lib --features cocoa-backend
cargo check --target aarch64-apple-darwin --examples --features cocoa-backend
cargo clippy --target aarch64-apple-darwin --all-targets --features cocoa-backend -- -D warnings
```

> **Off-Mac note (B-452 resolved 2026-09-18):** the `--lib`, `--examples`, and
> `--tests` checks all run from Windows/Linux hosts. Criterion is now behind the
> optional `bench` feature, so example/test graphs no longer pull `alloca` or
> need a Darwin `cc`. Only linking, AppKit runtime behavior, and screenshots
> need the Mac.

These checks catch Rust type errors, feature-gate mistakes, missing trait methods, and invalid AppKit binding calls. They do not prove linking, selector behavior, event delivery, layout, accessibility, or visual output.

Keep the host regression lane green as well:

```bash
cargo test
cargo check --examples
cargo test --examples
```

### 4. Native Smoke Order

Run the smallest smoke first, then widen the surface. Keep one process per smoke and close every window before the next scenario.

1. **Bootstrap:** create/show/close a `Window`; verify the process exits without a stranded AppKit event loop.
2. **Core controls:** create `Button`, `Label`, `TextInput`, `Checkbox`, and `RadioButton`; verify visible labels, checked state, enabled state, size, position, tooltip, and activation.
3. **Events:** click a button, toggle controls, edit text, submit text with Return, resize the window, and close it. Record the exact `UiEvent` sequence.
4. **Collections:** run `gui_widget_list_view`, `gui_widget_data_list`, `gui_widget_tree_view`, and `gui_widget_data_grid`. Verify populated rows, selection, activation, multi-selection, and row drag/drop.
5. **Dialogs and menus:** run the file chooser, alert/confirm, menu, clipboard, and context-menu flows. Verify cancel paths as well as successful paths.
6. **Canvas and images:** verify scene paint, replacement, resize, background, and typed unsupported paths. Do not treat a stored scene or a successful `set_*` call as paint evidence.
7. **Accessibility:** read back accessible name, description, role, and state after creation and after a live setter update. Run VoiceOver checks for at least one button, text field, collection, and canvas.

The current high-risk smoke is the table bridge. AppKit selectors for `NSTableView`/`NSOutlineView` are compile-valid but can still be wired incorrectly at runtime.

`gui_widget_toolbar` reports a structured `UnsupportedWidget("toolbar")` on
Cocoa until B-392 lands - that refusal is the expected current behavior, not a
smoke failure.

### 5. Table-Bridge Smoke Checklist

For each of ListView, DataList, TreeView, and DataGrid:

- Confirm the native view is an `NSTableView` or `NSOutlineView` inside an `NSScrollView`.
- Confirm rows/cells are populated from the expected model, not only from the widget title.
- Call `set_selected_index` or `set_selected_indices`; verify the visible selection moves.
- Click a row and verify `SelectionChanged` carries the expected text and index.
- Double-click a row and verify `Activated` carries the expected index.
- Start and complete a row drag; verify `DragStarted` then `Dropped` with the target index.
- Expand a tree node and verify child labels and parent/child identity.
- Resize the window and confirm the table remains attached and scrollable.
- Remove the widget and confirm no callback arrives after teardown.

Save a short transcript or test log for each collection kind. A blank table, missing delegate callback, or selector warning is a failure even if the process stays alive.

### 6. Screenshot Evidence

Use the repository capture script only after the focused smoke is green. The
script is window-scoped and size-validated: it resolves the example window's
`CGWindowID` through the CoreGraphics window list (JXA), captures exactly that
window (`screencapture -l<cgid>`, with a validated `-R` region fallback), and
checks every saved PNG with `sips` against the window bounds (1x/2x, 3%
tolerance). A mismatch is deleted and counted as a failure - a whole-desktop
grab can no longer be committed (B-446/B-448).

Full-lane capture:

```bash
bash scripts/capture_macos_screenshots.sh
python scripts/update_screenshot_gallery.py --verify
```

Capture the 18 cells removed from the tree on 2026-09-19 (B-480: the frames
that were whole-desktop grabs, or the wrong/leftover window, including one that
exposed the operator's desktop and agent chat). The originals remain in git
history for comparison; the tree must only ever hold validated, privacy-swept
window captures. B-447 owned 6 window-missing files; B-448 owned 12 wrong or
leftover windows:

```bash
for ex in \
  gui_file_manager gui_todo_board gui_background_tasks gui_declarative_demo \
  gui_event_dispatch gui_menu_example \
  gui_calculator gui_wizard gui_access gui_taborder gui_keyboard \
  gui_widget_container_scroll gui_widget_data_grid gui_vulkan_paint \
  gui_photo_gallery gui_preferences gui_spin_control gui_widget_theme; do
  bash scripts/capture_macos_screenshots.sh --example "$ex" || echo "FAILED: $ex"
done
python scripts/update_screenshot_gallery.py --verify
```

If an example never raises its window, let the capture script's 20-second
window discovery fail loudly instead of retrying blindly; the
`NGRS_*_AUTOCLOSE_MS`-style hooks that would make this deterministic are B-442.
`gui_menu_example` may need the menu closed before capture.

For the legacy full-desktop assets (pre-hardening),
`scripts/crop_macos_screenshots.py` detects the window rectangle and re-crops
them; run it as a dry-run audit first (`python scripts/crop_macos_screenshots.py`),
then `--write` only for assets that classify `ok`. New captures are already
window-only - do not crop them. The crop utility needs `pillow` and `numpy`.

Inspect the actual PNGs for:

- native control affordances, not merely labels drawn by the app;
- correct table/tree rows and selection state;
- no clipped text, blank panes, stale data, or wrong-window contamination;
- correct window ownership and close behavior;
- no personal files or machine-specific paths in gallery assets.

Store temporary captures under `target/`, never directly over committed assets
during investigation. Refresh committed screenshots only after visual
inspection and gallery verification.

### 7. Backlog Closure Protocol

For every Cocoa row:

1. Re-read the row immediately before claiming it.
2. Separate compile evidence, unit/functional evidence, runtime smoke, and screenshot evidence in the notes.
3. Name the exact command and artifact path for every passing lane.
4. Keep the row open when a required macOS runtime or VoiceOver check is missing.
5. Mark it done only after the native smoke and any required screenshot/evidence artifact exists.
6. If the smoke exposes a defect, file a focused child row rather than silently broadening the current claim.

Recommended evidence note shape:

```text
Cross compile: PASS (`cargo check ...`).
Host regression: PASS (`cargo test`, `cargo check --examples`).
macOS runtime: PASS; smoke commit/version and scenario names recorded.
Screenshots: PASS; artifact directory and gallery verification recorded.
Unverified: none / list the exact remaining lane.
```

### 8. Failure Triage

- **`failed to find tool cc` or SDK/framework errors:** fix Xcode Command Line Tools and SDK selection before changing Rust code.
- **Cross-target check fails but host tests pass:** inspect the macOS-gated module and feature dependencies; do not infer a runtime defect.
- **Process hangs after the last window closes:** inspect the AppKit pump, delegate teardown, and retained target/delegate objects.
- **Events arrive twice or after removal:** inspect target/delegate retention and registry cleanup before changing shared event semantics.
- **Rows render empty but setters return `Ok`:** treat as a native smoke failure; inspect data-source/delegate selectors and model ownership.
- **Screenshot differs only in font or scale:** record the display scale and system appearance first; do not loosen assertions until the difference is classified.

### 9. Required Handoff

At the end of a macOS session, leave:

- the exact commit and tool versions;
- commands and exit codes;
- native smoke scenario names;
- screenshot/evidence artifact paths;
- known failures with reproduction commands;
- the next backlog row or explicit blocker.

## Backend Bounty

`native-gui-rs` currently provides rock-solid native implementations for **Windows (Win32)**, **Linux (GTK4)**, and headless **CI (Mock)**.

The final piece of the cross-platform puzzle is **macOS (Cocoa)**.

Rather than building a subpar, rushed macOS backend, we are launching a community bounty to fund the proper implementation of the Cocoa backend using `objc` and `cocoa` crates.

### The Goal
To achieve 100% feature parity with the Win32 and GTK4 backends on macOS, including:
- Native application menus and shortcuts
- All 25+ shared widgets (Buttons, DataGrids, FileChooserDialogs)
- Vulkan/Metal canvas embedding
- Accessibility (VoiceOver) support

### How to Sponsor

We are pooling funds to sponsor a dedicated Rust/macOS systems engineer to complete this milestone. If you or your company wants to see `native-gui-rs` run natively on Apple Silicon without webviews, please consider sponsoring:

1. **GitHub Sponsors:** [Sponsor the project here](#) *(link your GitHub Sponsors profile)*
2. **Open Collective:** [Contribute to the macOS Milestone](#) *(link your Open Collective)*

**Corporate Sponsors ($500+):**
If your company sponsors the macOS backend, your logo will be permanently placed in the `README.md` as a "Platform Founding Sponsor", and you will receive priority issue triage for all your internal desktop tooling needs.

Read the [Detailed Design](#detailed-design) to see where we left off.
