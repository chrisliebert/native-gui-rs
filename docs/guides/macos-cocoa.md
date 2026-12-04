# macOS (Cocoa) Backend

The single maintained document for the macOS backend: requirements, detailed
design (with implementation status), test plan, contributor runbook, and the
sponsorship bounty.

> **Consolidated 2026-09-18** from `docs/macos-requirements.md`,
> `docs/macos-detailed-design.md`, `docs/macos-test-plan.md`,
> `docs/macos-contributor-runbook.md`, and `docs/macos-bounty.md`; the
> pre-merge files remain in git history.

## Requirements

Canonical v1.0 requirements and user stories live in `docs/prds/prd-core.md` (`GH-005`); this document details the Cocoa backend specifically.

### Overview
The macOS backend provides native desktop GUI rendering for `native-gui` applications running on macOS. It uses `objc2`, `objc2-foundation`, and `objc2-app-kit` to interface with AppKit controls.

### Functional Requirements
1. **Window Management:** Create, show, and handle events for native macOS windows (`NSWindow`).
2. **Widget Parity:** Map supported `WidgetKind` variants to AppKit controls (`NSTextField`, `NSButton`, and others); report unsupported capabilities explicitly rather than implying every shared kind has a Cocoa equivalent.
3. **Event Loop:** Implement `UiEvent` polling and dispatching via the `NSApplication` run loop.
4. **Layout:** Translate shared container layouts (vertical/horizontal) into macOS coordinate layouts.
5. **Dialogs:** Implement `FileChooserDialog` using `NSOpenPanel` and `AlertDialog` using `NSAlert`.
6. **Clipboard:** Implement clipboard operations using `NSPasteboard`.

### Non-Functional Requirements
1. **Performance:** UI rendering and event handling must not block the main thread unnecessarily.
2. **Safety:** Encapsulate unsafe Objective-C message passing within safe Rust abstractions.

## Detailed Design

### Architecture

> **Historical pre-split sketch:** The trait/module names in this subsection (`crate::ui::Backend`, `crate::error::Error`, and future tense) date from the initial design draft before the multi-crate split. The shipped implementation lives in `crates/native-gui-cocoa/src/lib.rs`, implements `native_gui_core::ui::Backend` returning `GuiResult<T>`, and is summarized under *Implementation history* and *Session status* below.

The macOS backend will implement the `Backend` trait defined in `crate::ui::Backend`.

#### Core Structures
- `MacosBackend`: The main state struct holding the `NSApplication` reference, active widgets, and event queues.
- `NativeWidget`: An enum mapping `WidgetKind` to AppKit objects such as `NSWindow`, `NSButton`, and `NSTextField`.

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
| `TextInput` | Editable `NSTextField`; a retained delegate reports live edits as `TextChanged` and provides optional completions |
| `TextArea` | `NSTextView` |
| `Checkbox` | `NSButton` (SwitchStyle) |
| `RadioButton`| `NSButton` (RadioStyle) |
| `ComboBox` | `NSComboBox` |

#### Layout System
macOS uses a bottom-left coordinate system natively. The backend will need to flip Y-coordinates when translating from the library's top-left coordinate system, or use `isFlipped` in custom `NSView` subclasses.

### Implementation history (2026-09-12)

The core milestone (backlog B-178) replaced the earlier free-function stub with
`MacosBackend`, a real `Backend` implementation in `crates/native-gui-cocoa/src/lib.rs`:

- Widget creation for `Window` (`NSWindow`), `Container` (`NSView`),
  `Button`/`Checkbox`/`RadioButton` (`NSButton`), and `Label`/`TextInput`
  (`NSTextField`, label styled non-editable/non-bezeled).
- Each `TextInput` retains its field delegate for live `TextChanged` events;
  disabling optional completion suggestions does not detach that event bridge.
- Lifecycle: `add_child`/`reparent`, `show`/`hide`/`remove`, `set_text`,
  `set_checked`, `set_enabled`, `set_size`, `set_position`, `set_tooltip`,
  `activate`, `data_dir`, and queue-backed `poll_event`/`wait_event` that pumps
  pending AppKit events through `sendEvent:`.
- Coordinates: each widget stores its desired top-left frame relative to its
  parent; the backend converts with `y_bottom = parent_height - y - height`.
- Not-yet-mapped operations return structured errors (`GuiError::Backend` with an
  internal tracking reference, or `GuiError::UnsupportedWidget` for kind guards)
  instead of silently no-op'ing.
- The backend is opt-in behind the `cocoa-backend` feature, matching the
  GTK/Win32 gating model (`crates/native-gui/src/lib.rs`).

B-179 added native input translation and the menu/dialog/clipboard surface:
runtime-declared Objective-C classes (`NativeGuiActionTarget`, `NativeGuiWindowDelegate`)
push `Clicked`/`MenuItemSelected`/`WindowClosed`/`WindowResized` into a
main-thread event queue drained by the pump. The window delegate implements
`windowShouldClose:` for `set_close_guard`: guarded requests emit
`CloseRequested` and return `NO`, while unguarded requests proceed to
`windowWillClose:` and emit `WindowClosed`. Menus map to `NSMenu` (the attached
menu becomes the app menu bar through `NSApp.setMainMenu_`) with key-equivalent
shortcut parsing; `show_confirm_dialog` uses app-modal `NSAlert.runModal`; the
clipboard uses `NSPasteboard`.

B-190 added the basic-control catalog (Slider, SpinBox, Separator, GroupBox,
ProgressBar, TextArea, ComboBox, Tabs, Image, DatePicker, LinkLabel) with real
AppKit controls and their setters, including tab pages from attached children
and a link registry feeding `LinkActivated`; clicking a `LinkLabel` asks
`NSWorkspace` to open its configured URL in the default application.
`Calendar` uses
`NSDatePickerStyleClockAndCalendar` with the `NSDatePickerElementFlagYearMonthDay`
elements, so the graphical picker displays dates rather than time-of-day or a
clock face (B-1124).

B-191 added the dialog/canvas catalog: `SplitPane` (`NSSplitView`, with
`set_container_direction` driving `NSSplitView.vertical`), `FileChooserDialog`
(a native button that runs an app-modal `NSOpenPanel` and reports the chosen
path as `SelectionChanged`), `AlertDialog` (a native button that shows the
registered message as an `NSAlert` with an `NSAlertStyle` per level;
`set_alert_level` updates the severity and `set_text` keeps the message in
sync), and `Canvas` (an `NativeGuiCanvasView` ObjC subclass registered at runtime;
`isFlipped` gives top-left scene coordinates and `drawRect:` replays
`CanvasScene` Rect/Line/Text/Image primitives with
`NSBezierPath`/`NSColor`/`NSString`/`NSImage`; `set_canvas_scene` stores the
scene and requests a redraw; mouse down, drag, release, and tracked movement
bridge as logical-coordinate `PointerDown`/`PointerMove`/`PointerUp` events).
The pointer bridge lets `gui_drawing_board` route native strokes into its shared raster
engine and repaint the resulting `CanvasSurface` (B-1135).
`set_background_color` paints through a layer-backed view, and `VulkanCanvas`
returns a structured `UnsupportedWidget` because macOS has no portable Vulkan
equivalent.

The `NSTableView`/`NSOutlineView` collection bridge (ListView, TreeView,
DataList, and DataGrid) and the macOS arm of `platform_backend.rs` are
implemented. B-645 records live macOS execution and interaction checks for
core and collection widgets. Native context menus are implemented; the B-645
result does not separately record a live context-menu interaction, so retain
that scenario in the smoke checklist rather than treating compilation or
screenshots as interaction evidence. The earlier B-181, B-189, and B-200
implementation rows are completed history, not remaining open work.
Modernization to `objc2` 0.6+ (B-632) resolved the clippy and deprecation
lanes, completely removing legacy `cocoa`/`objc` dependencies.

### Session status (2026-10-03; M1 shipped / verified)

The M1 backend-parity milestone is shipped / verified. This milestone status
does not claim that every shared capability maps to Cocoa or that Cocoa is
generally feature-complete; unsupported capabilities remain explicit.

- **B-632 (DONE)**: Modernized `crates/native-gui-cocoa/src/lib.rs` to modern `objc2` (0.6.4),
  `objc2-foundation` (0.3.2), and `objc2-app-kit` (0.3.2), completely removing the
  deprecated `cocoa 0.26` and `objc 0.2` dependencies.
- **Screenshot lane**: Eliminated the unisolated whole-desktop captures. `docs/screenshots/manifest.json`
  currently records **75 of 76** Cocoa screenshot examples captured (the 74 examples in
  `scripts/capture_macos_screenshots.sh --category all` plus `gui_multi_select_dropdown` via
  `--example gui_multi_select_dropdown`); `gui_widget_vulkan_canvas` is the sole explicitly
  unsupported entry on macOS (`UnsupportedCapability("vulkan_surface")`). CoreGraphics window
  discovery and bounds validation provide window-scoped Retina captures.
- **System tray (`NSStatusItem`/`NSMenu`) & `tray_live_smoke` (CAP-006)**: Implemented with `NSStatusItem` /
  `NSStatusBar` menu reuse (`MenuId` attached as `NSMenu` dispatches `UiEvent::MenuItemSelected`; an item
  with a menu pops that menu per AppKit semantics, while an item without a menu triggers its button action
  to dispatch `UiEvent::Clicked` with `WidgetId(tray_id.get())`), tooltip/visibility mapping,
  `removeStatusItem:` teardown, and transactional icon creation/replacement/restore (`create_tray_icon_with_icon`
  and `set_tray_icon_icon` decoding encoded image containers or square straight-alpha RGBA rasters, with
  `None` restoring the platform default image). Live AppKit behavior is verified by `cocoa_system_tray_contract`
  (`crates/native-gui/tests/cocoa_contracts.rs`), bitmap pixel-readback unit tests (`crates/native-gui-cocoa/src/lib.rs`),
  and the main-thread `tray_live_smoke` example (`crates/native-gui-cocoa/examples/tray_live_smoke.rs`).
- **Native runtime verification (B-645 DONE)**: Full test suite passing on macOS Apple
  Silicon; live AppKit window execution, event loops, and control interactions were
  verified across core and collection widgets. Consult MATRIX-007 for the current
  verification commands rather than relying on an old aggregate test count.
- **Off-Mac verification (B-452 resolved)**: the `--lib`, `--examples`,
  and `--tests` cross-checks all run from Windows/Linux hosts; Criterion moved
  behind the optional `bench` feature, so example/test graphs no longer need a
  Darwin `cc`. Linking, AppKit runtime behavior, and screenshots still need a Mac.
- **Layout, boundary, and toolbar fixes (B-650..B-656 DONE)**:
  - **B-650 (Container flow, SpinBox, TreeView, TextArea)**: Implemented `plan_flow`
    automatic container flow layout mirroring Win32 `layout_plan` (8px default gap,
    padding/direction support, GroupBox title inset, cross-axis fill, lone-child grow,
    reflow on mutation); wrapped `NSStepper` with an `NSTextField` in a composite
    `NSView` for `SpinBox`; added `tree_items_from_text` parsing and post-datasource
    `reloadData`/`expandItem` for `TreeView`; fixed `TextArea` background color
    painting via `documentView`.
  - **B-651 (Link affordances, toolbar text bezels, grid columns)**: Styled `LinkLabel`
    with native blue underline (`NSColor linkColor`, single underline, leading alignment);
    added bordered bezels to `NSToolbarItem` text buttons with `IconOnly` display mode
    to eliminate duplicate captions and empty circles; verified all 5 `DataGrid` columns
    render without clipping.
  - **B-652 (Separator aspect, grid status stacking)**: Gave `Separator` positive natural
    frame filling the cross axis as a 1 pt rule (`NSBoxSeparator` aspect orientation for
    horizontal and vertical rules), resolving label overlap; positioned `DataGrid` status
    label below table rows.
  - **B-653 (Split-pane layout and non-anchor positioning)**: Set `NSSplitView` vertical
    orientation by default (matching GTK Paned / Win32 Horizontal); implemented `split_ratios`
    and `plan_split` respecting `dividerThickness`; treated `(0,0)` position as unanchored
    (Win32 parity), resolving Ready/Redo text overlap in `gui_wysiwyg_editor`.
  - **B-654 (Surface boundary bezels and canvas shadow)**: Added `NSBezelBorder` to
    `NSScrollView` for `DataList`, `DataGrid`, `TreeView`, and `TextArea` to ensure clear
    control boundaries against light/white macOS system backgrounds; added `NSShadow` drop
    shadow to `Canvas`.
  - **B-655 (Toolbar native SF Symbols)**: Mapped standard toolbar action roles (New, Open,
    Save, Preferences, Delete) to native SF Symbols in `NSToolbarItem`, replacing empty circle artifacts.
  - **B-656 (Spin control window capture)**: Targeted live 440x252 window during capture
    window discovery instead of the 500x500 offscreen dummy system window, replacing the solid-black asset.
  - **Native contracts suite (`crates/native-gui/tests/cocoa_contracts.rs`)**: Formalized live AppKit contract
    tests covering `automatic_flow_layout` (B-650), `link_and_toolbar_affordances` (B-651, B-655),
    `separator_and_grid_stacking` (B-652), `split_pane_side_by_side` (B-653), and
    `empty_surfaces_keep_boundaries` (B-654).

## Test Plan

### Overview
This test plan outlines the verification strategy for the `native-gui` macOS backend, ensuring functional parity with the existing GTK and Win32 backends.

### 1. Unit Testing
The headless suite lives in `crates/native-gui-cocoa/src/lib.rs` and runs on every CI
pass (`cocoa-macos` cell): `cargo nextest run --profile ci --no-default-features
--features cocoa-backend` plus an explicit `cargo test --features cocoa-backend`
step (doctests included, B-463). It covers:
- **Widget Spec Translation:** creation metadata for every `WidgetKind` (default
  sizes/positions, explicit-spec override) plus the tree/list/row models the
  table data source serves.
- **Setter validation:** every shared `WidgetProperty` x `WidgetKind` pair answers
  exactly the applicability matrix — supported pairs pass, refused pairs return
  the typed `UnsupportedWidget(operation)` error rather than panicking.
- **Signal-to-`UiEvent` translation:** the Objective-C target/action and window
  delegate classes are invoked through their registered selectors and must report
  `Clicked`, `MenuItemSelected`, `LinkActivated`, `Activated`, guarded
  `CloseRequested`, and unguarded `WindowClosed` (with the nil-notification resize
  guard) into the bridge queue.
- **Accessibility mapping:** every portable role resolves to an AppKit role string.
- **Coordinate Conversion (hardware lane):** the top-left to bottom-left flip math
  runs inside `apply_frame`, which needs a live window; include it in native
  smoke evidence rather than treating the headless suite as runtime coverage.

### 2. Functional Testing (Manual / Semi-Automated)
- **App Launch:** Run `cargo run --example gui_multi_widget --features cocoa-backend` on a macOS machine and verify that all widgets render correctly.
- **Native Contracts Suite:** Run `cargo test --test cocoa_contracts --features cocoa-backend` to verify AppKit frame geometry, automatic flow layout (B-650), link/toolbar affordances (B-651, B-655), separator/grid stacking (B-652), split view pane ratios (B-653), and surface boundary bezels/shadow (B-654).
- **Event Dispatching:** Ensure that clicks, text inputs, and window resize events trigger the appropriate `UiEvent`s.
- **Dialogs:** Trigger `FileChooserDialog` and `AlertDialog` and verify they present natively and return correct results.
- **Clipboard:** Verify copy/paste interoperability between the native macOS clipboard and the application's data grids.

### 3. CI Integration
Two `macos-latest` cells cover the lane today (`.github/workflows/ci.yml`):

- `mock-macos` - the Mock suite and example checks on macOS (MATRIX-006).
- `cocoa-macos` - `cargo nextest run --profile ci --no-default-features
  --features cocoa-backend`, an explicit `cargo test --features cocoa-backend`
  pass (doctests included; B-463), `cargo check --examples --features
  cocoa-backend`, and clippy (MATRIX-007, recorded L0-L2 headless).

The `cocoa-macos` CI cell remains a compile/test/clippy lane and does not run
headful screenshot capture. The manual capture lane has since completed: the
current supported-example PNGs are window-scoped and gallery-verified as
recorded in [Session status](#session-status-2026-10-03-m1-shipped--verified). Keep runtime and screenshot evidence distinct from
the headless CI result.

## Contributor Runbook

This is the execution plan for a contributor with access to a real macOS host. It is intentionally operational: run the lanes in order, capture evidence before closing a Cocoa backlog row, and keep compile-only results separate from AppKit runtime results.

### Session kickoff (run from Terminal.app)

The macOS editor has been unreliable; everything below works from a plain
terminal. Start with:

```bash
git pull --ff-only
git status --short
python3 scripts/check_backlog.py
cargo build --features cocoa-backend --examples
cargo test --features cocoa-backend
cargo test --test cocoa_contracts --features cocoa-backend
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

The backend uses the modern `objc2` 0.6+ (`objc2-foundation` 0.3.2, `objc2-app-kit` 0.3.2) stack (migrated in B-632); legacy `cocoa`/`objc` crates have been completely removed.

### 2. Establish A Clean Baseline

From a fresh checkout or a clean worktree:

```bash
git status --short
python scripts/check_backlog.py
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
6. **Canvas and images:** drag on the canvas and verify `PointerDown`/`PointerMove`/`PointerUp`, visible stroke pixels, scene paint, replacement, resize, background, and typed unsupported paths. Do not treat a stored scene or a successful `set_*` call as paint evidence.
7. **Accessibility (Verified — B-1122):** read back accessible name, description, role, and state after creation and after a live setter update. Live VoiceOver audit verified on macOS (Darwin 27.0.1, Apple Silicon M4) across native `Button` (`AXButton`), `TextInput` (`AXTextField`), `TextArea` (`AXTextArea` in `AXScrollArea`), `Checkbox` (`AXCheckBox`), `ComboBox` (`AXComboBox`), `ProgressBar` (`AXProgressIndicator`), and collections (`NSTableView`/`AXTable` with populated rows and columns in `gui_widget_data_grid`), confirming spoken speech synthesis and dynamic AT notifications (`ValueChanged`, `TextChanged`, `FocusChanged`, and dialog announcements).

The current high-risk smoke is the table bridge. AppKit selectors for `NSTableView`/`NSOutlineView` are compile-valid but can still be wired incorrectly at runtime.

The Cocoa toolbar is implemented. Its unsupported vertical orientation is an
explicit capability refusal; exercise the supported toolbar behavior separately
from the vertical-orientation refusal.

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

For a future single-example refresh, capture only the named example and then
verify the manifest and gallery:

```bash
bash scripts/capture_macos_screenshots.sh --example gui_widget_button
python scripts/update_screenshot_gallery.py --verify
```

If window discovery fails, let the capture script report the failure instead of
retrying blindly.

Each launch is also bounded by the example's own autoclose hook (B-442): the
script exports `NATIVE_GUI_<APP>_AUTOCLOSE_MS` plus the shared
`NATIVE_GUI_EXAMPLE_AUTOCLOSE_MS` fallback (default 45000 ms, `--autoclose-ms` or
`NATIVE_GUI_MACOS_AUTOCLOSE_MS` to change it), so an example that owns its event loop
ends by itself once the budget elapses instead of depending on the script's
`kill`. The budget must stay above the capture window (window discovery +
`--delay` + the gallery delay), and the script prints whether each example
exited on its own or had to be stopped. The library `app::run` bootstrap now
honors the generic budget (B-1005), and the hand-written tray loop honors its
specific budget with the generic fallback (B-1021), then destroys its status
item normally. The same variables drive the GTK headless runner.

Main-thread Cocoa regressions are executable examples in the backend crate:
`cargo run -p native-gui-cocoa --example grid_column_refresh_smoke` validates changing
grid column counts, exact row counts and fixed-height single-line tail
truncation; `dynamic_menu_smoke` validates menu
mutation and subtree removal; `toolbar_accessibility_smoke` reads icon-only
tool names before and after updates; `tray_live_smoke` checks native image pixels.
Do not move those AppKit mutations onto libtest worker threads: synchronous
main-thread notifications can deadlock even with a test mutex (B-1030).

For grid formatting/editing without optional modules, run
`cargo test -p native-gui --test cocoa_contracts --no-default-features --features cocoa-backend`.
The grid cell contract reads AppKit's single-line, wrapping and tail-ellipsis
properties after each column rebuild (B-1052); payload text is not rewritten.

`shared_layout_smoke` compares every native frame with its shared owned-layout frame
(`crates/native-gui-core/src/layout`) across resize cycles. Computed geometry owns those nodes; Cocoa's native flow
and split-divider positioning must not overwrite it. Imperative trees that
never opt into a shared layout pass retain their native flow behavior (B-1035).

Captures from `scripts/capture_macos_screenshots.sh` are already window-only,
so they need no cropping.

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

The macOS (Cocoa) backend is shipped and verified using the modern `objc2` stack.
Consult the current [testing matrix](../quality/testing-matrix.md) and [widget reference](../reference/widget-reference.md) for capability details.
For project funding configuration, see [`.github/FUNDING.yml`](../../.github/FUNDING.yml) (verify Sponsors onboarding prior to public launch).
