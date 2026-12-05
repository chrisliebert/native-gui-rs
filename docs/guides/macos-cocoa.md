# macOS (Cocoa) Backend

Everything about the macOS backend in one place: what it does, how it maps the
shared widgets onto AppKit, how it is tested, and how to work on it with a Mac.

## Requirements

The shared v1.0 requirements live in [`docs/prds/prd-core.md`](../prds/prd-core.md). This page covers the Cocoa backend specifically.

### Overview
The macOS backend renders `native-gui` applications with real AppKit controls. It talks to AppKit through `objc2`, `objc2-foundation` and `objc2-app-kit`.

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

The backend lives in `crates/native-gui-cocoa/src/lib.rs`. `MacosBackend`
implements `native_gui_core::ui::Backend` and returns `GuiResult<T>` like the
other backends. It is opt-in behind the `cocoa-backend` feature, the same way
GTK and Win32 are gated (`crates/native-gui/src/lib.rs`), and it uses the
`objc2` 0.6 stack (`objc2-foundation` 0.3.2, `objc2-app-kit` 0.3.2).

#### Events
Two Objective-C classes declared at runtime, `NativeGuiActionTarget` and
`NativeGuiWindowDelegate`, push `Clicked`, `MenuItemSelected`, `WindowClosed`
and `WindowResized` into a main-thread event queue. `poll_event` and
`wait_event` drain that queue and pump pending AppKit events through
`sendEvent:`.

The window delegate implements `windowShouldClose:` for `set_close_guard`. A
guarded close emits `CloseRequested` and returns `NO`; an unguarded one goes on
to `windowWillClose:` and emits `WindowClosed`.

#### Widget Mapping
| `WidgetKind` | AppKit Control |
|---|---|
| `Window` | `NSWindow` |
| `Container` | `NSView` |
| `Button` | `NSButton` (PushStyle) |
| `Label` | `NSTextField` (LabelStyle: not editable, no bezel) |
| `TextInput` | Editable `NSTextField`; a retained delegate reports live edits as `TextChanged` and provides optional completions |
| `TextArea` | `NSTextView` |
| `Checkbox` | `NSButton` (SwitchStyle) |
| `RadioButton`| `NSButton` (RadioStyle) |
| `ComboBox` | `NSComboBox` |
| `SpinBox` | `NSStepper` paired with an `NSTextField` in one `NSView` |
| `Calendar` | `NSDatePicker` (`NSDatePickerStyleClockAndCalendar`, year-month-day elements, so it shows dates rather than a clock) |
| `SplitPane` | `NSSplitView`; `set_container_direction` sets `NSSplitView.vertical` |
| `FileChooserDialog` | A native button that runs an app-modal `NSOpenPanel` and reports the chosen path as `SelectionChanged` |
| `AlertDialog` | A native button that shows its message as an `NSAlert`, with an `NSAlertStyle` per level |
| `ListView`, `DataList`, `TreeView`, `DataGrid` | `NSTableView` / `NSOutlineView` inside an `NSScrollView` |
| `Toolbar` | A window-owned `NSToolbar` |
| `Canvas` | `NativeGuiCanvasView`, a flipped `NSView` subclass that replays the `CanvasScene` |
| `MetalCanvas` | An `NSView` backed by a `CAMetalLayer` |

Slider, Separator, GroupBox, ProgressBar, Tabs, Image, DatePicker and LinkLabel
also map to real AppKit controls with their setters. Tab pages come from
attached children. Clicking a `LinkLabel` emits `LinkActivated` and asks
`NSWorkspace` to open its URL in the default app.

`VulkanCanvas` returns a structured `UnsupportedWidget`, because macOS has no
portable Vulkan surface; `MetalCanvas` is the GPU surface there. Operations a
kind doesn't support return `GuiError::UnsupportedWidget` instead of silently
doing nothing.

#### Menus, dialogs and clipboard
Menus map to `NSMenu`. The attached menu becomes the app's menu bar through
`NSApp.setMainMenu_`, and shortcuts are parsed into key equivalents.
`show_confirm_dialog` uses an app-modal `NSAlert.runModal`, and the clipboard
uses `NSPasteboard`. Native context menus are implemented too.

#### Canvas
`NativeGuiCanvasView` sets `isFlipped`, so scene coordinates start at the top
left. `drawRect:` replays the `CanvasScene` Rect, Line, Text and Image
primitives with `NSBezierPath`, `NSColor`, `NSString` and `NSImage`, and
`set_canvas_scene` stores the scene and asks for a redraw. Mouse down, drag,
release and tracked movement arrive as `PointerDown`, `PointerMove` and
`PointerUp` in logical coordinates. That's how `gui_drawing_board` routes
strokes into its shared raster engine and repaints the resulting
`CanvasSurface`. `set_background_color` paints through a layer-backed view.

#### Layout System
macOS puts the origin at the bottom left, while the library works from the top
left. Each widget stores its top-left frame relative to its parent, and the
backend converts with `y_bottom = parent_height - y - height`. Custom views
such as the canvas set `isFlipped` instead.

Containers lay out their children with `plan_flow`, which mirrors the Win32
`layout_plan`: an 8 px default gap, padding and direction, a GroupBox title
inset, cross-axis fill, a single child that grows, and reflow when children
change. `plan_split` places split panes and respects `dividerThickness`. A
`(0,0)` position counts as unanchored, matching Win32. When a tree opts into
the shared layout engine (`crates/native-gui-core/src/layout`), the computed
frames win and Cocoa's own flow doesn't overwrite them.

#### Details that keep controls looking right
- `LinkLabel` uses the system link color (`NSColor linkColor`) with a single
  underline.
- Toolbar text buttons get a bordered bezel, and the standard roles (New, Open,
  Save, Preferences, Delete) use SF Symbols.
- `Separator` is a 1 pt `NSBox` rule that fills the cross axis.
- `DataList`, `DataGrid`, `TreeView` and `TextArea` sit in an `NSScrollView`
  with `NSBezelBorder`, so their edges stay visible on light backgrounds, and
  `Canvas` has an `NSShadow`.
- `TextArea` paints its background through its `documentView`.

#### System tray
The tray uses `NSStatusItem` with `NSStatusBar` menus. An attached `MenuId`
becomes an `NSMenu` that dispatches `UiEvent::MenuItemSelected`. An item with a
menu pops that menu, as AppKit does; an item without one emits
`UiEvent::Clicked` with `WidgetId(tray_id.get())`. Tooltips and visibility map
across, teardown calls `removeStatusItem:`, and icons can be created, replaced
and restored (`create_tray_icon_with_icon` and `set_tray_icon_icon` take
encoded images or square straight-alpha RGBA; `None` restores the default
image). `cocoa_system_tray_contract` in `crates/native-gui/tests/cocoa_contracts.rs`,
pixel-readback unit tests in `crates/native-gui-cocoa/src/lib.rs`, and the
`tray_live_smoke` example in `crates/native-gui-cocoa/examples/` check it on a
real Mac.

### What has been verified on a Mac

- The full test suite passes on Apple Silicon, with live AppKit windows, event
  loops and control interactions across the core and collection widgets.
  The [testing matrix](../quality/testing-matrix.md) lists the commands for
  the `cocoa-macos` cell.
- `crates/native-gui/tests/cocoa_contracts.rs` holds live AppKit contract
  tests, including `automatic_flow_layout`, `link_and_toolbar_affordances`,
  `separator_and_grid_stacking`, `split_pane_side_by_side` and
  `empty_surfaces_keep_boundaries`.
- `docs/screenshots/manifest.json` records **80 of 81** examples captured on
  Cocoa (the roster in `scripts/capture_macos_screenshots.sh --category all`).
  `gui_widget_vulkan_canvas` is the one example that macOS doesn't support
  (`UnsupportedCapability("vulkan_surface")`). Captures are window-scoped
  Retina images, found through CoreGraphics window discovery and checked
  against the window bounds.
- Native context menus are implemented, but the recorded live checks don't
  include a context-menu interaction, so keep that scenario in the smoke
  checklist below.

Not every shared capability maps to Cocoa, and the ones that don't are refused
explicitly rather than faked.

## Test Plan

### Overview
This test plan outlines the verification strategy for the `native-gui` macOS backend, ensuring functional parity with the existing GTK and Win32 backends.

### 1. Unit Testing
The headless suite lives in `crates/native-gui-cocoa/src/lib.rs` and runs on every CI
pass (`cocoa-macos` cell): `cargo nextest run --profile ci --no-default-features
--features cocoa-backend` plus an explicit `cargo test --features cocoa-backend`
step (doctests included). It covers:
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
- **Native Contracts Suite:** Run `cargo test --test cocoa_contracts --features cocoa-backend` to verify AppKit frame geometry, automatic flow layout, link/toolbar affordances, separator/grid stacking, split view pane ratios, and surface boundary bezels/shadow.
- **Event Dispatching:** Ensure that clicks, text inputs, and window resize events trigger the appropriate `UiEvent`s.
- **Dialogs:** Trigger `FileChooserDialog` and `AlertDialog` and verify they present natively and return correct results.
- **Clipboard:** Verify copy/paste interoperability between the native macOS clipboard and the application's data grids.

### 3. CI Integration
Two `macos-latest` cells cover the lane today (`.github/workflows/ci.yml`):

- `mock-macos` — the Mock suite and example checks on macOS.
- `cocoa-macos` - `cargo nextest run --profile ci --no-default-features
  --features cocoa-backend`, an explicit `cargo test --features cocoa-backend`
  pass (doctests included), `cargo check --examples --features
  cocoa-backend`, and clippy. The [testing matrix](../quality/testing-matrix.md)
  records this cell as L0–L2 headless.

The `cocoa-macos` CI cell is a compile, test and clippy lane; it doesn't open
windows or take screenshots. Screenshots come from the manual capture lane
described below, so keep runtime and screenshot results separate from the
headless CI result.

## Contributor Runbook

This is the working plan for a contributor with a real Mac. Run the lanes in order, record what each one showed, and keep compile-only results separate from AppKit runtime results.

### Session kickoff (run from Terminal.app)

Everything below works from a plain terminal. Start with:

```bash
git pull --ff-only
git status --short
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

Then work through the sections below in order, and write up results as described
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

The backend uses the `objc2` 0.6 stack (`objc2-foundation` 0.3.2, `objc2-app-kit` 0.3.2).

### 2. Establish A Clean Baseline

From a fresh checkout or a clean worktree:

```bash
git status --short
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

> **Off-Mac note:** the `--lib`, `--examples`, and `--tests` checks all run
> from Windows/Linux hosts. Criterion sits behind the optional `bench` feature,
> so example and test builds don't pull `alloca` or need a Darwin `cc`. Only
> linking, AppKit runtime behavior, and screenshots need the Mac.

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
7. **Accessibility (Verified):** read back accessible name, description, role, and state after creation and after a live setter update. Live VoiceOver audit verified on macOS (Darwin 27.0.1, Apple Silicon M4) across native `Button` (`AXButton`), `TextInput` (`AXTextField`), `TextArea` (`AXTextArea` in `AXScrollArea`), `Checkbox` (`AXCheckBox`), `ComboBox` (`AXComboBox`), `ProgressBar` (`AXProgressIndicator`), and collections (`NSTableView`/`AXTable` with populated rows and columns in `gui_widget_data_grid`), confirming spoken speech synthesis and dynamic AT notifications (`ValueChanged`, `TextChanged`, `FocusChanged`, and dialog announcements).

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
tolerance). A mismatch is deleted and counted as a failure, so a whole-desktop
grab can't end up in the repository.

Full-lane capture:

```bash
bash scripts/capture_macos_screenshots.sh
python scripts/update_screenshot_gallery.py --verify
```

To refresh a single example, capture only that one and then verify the
manifest and gallery:

```bash
bash scripts/capture_macos_screenshots.sh --example gui_widget_button
python scripts/update_screenshot_gallery.py --verify
```

If window discovery fails, let the capture script report the failure instead of
retrying blindly.

Each launch is also bounded by the example's own autoclose hook: the
script exports `NATIVE_GUI_<APP>_AUTOCLOSE_MS` plus the shared
`NATIVE_GUI_EXAMPLE_AUTOCLOSE_MS` fallback (default 45000 ms, `--autoclose-ms` or
`NATIVE_GUI_MACOS_AUTOCLOSE_MS` to change it), so an example that owns its event loop
ends by itself once the budget elapses instead of depending on the script's
`kill`. The budget must stay above the capture window (window discovery +
`--delay` + the gallery delay), and the script prints whether each example
exited on its own or had to be stopped. The library `app::run` bootstrap
honors the generic budget, and the hand-written tray loop honors its
specific budget with the generic fallback, then destroys its status
item normally. The same variables drive the GTK headless runner.

Main-thread Cocoa regressions are executable examples in the backend crate:
`cargo run -p native-gui-cocoa --example grid_column_refresh_smoke` validates changing
grid column counts, exact row counts and fixed-height single-line tail
truncation; `dynamic_menu_smoke` validates menu
mutation and subtree removal; `toolbar_accessibility_smoke` reads icon-only
tool names before and after updates; `tray_live_smoke` checks native image pixels.
Do not move those AppKit mutations onto libtest worker threads: synchronous
main-thread notifications can deadlock even with a test mutex.

For grid formatting/editing without optional modules, run
`cargo test -p native-gui --test cocoa_contracts --no-default-features --features cocoa-backend`.
The grid cell contract reads AppKit's single-line, wrapping and tail-ellipsis
properties after each column rebuild; payload text is not rewritten.

`shared_layout_smoke` compares every native frame with its shared owned-layout frame
(`crates/native-gui-core/src/layout`) across resize cycles. Computed geometry owns those nodes; Cocoa's native flow
and split-divider positioning must not overwrite it. Imperative trees that
never opt into a shared layout pass retain their native flow behavior.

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

### 7. Recording Results

For every Cocoa change:

1. Keep compile results, unit and functional tests, runtime smoke and screenshots separate in your notes.
2. Name the exact command and artifact path for every lane that passed.
3. Don't call the change done while a required macOS runtime or VoiceOver check is missing.
4. Call it done only once the native smoke passes and any screenshots it needs exist.
5. If the smoke turns up a bug, open a separate issue for it rather than quietly widening the current change.

A results note can look like this:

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
- anything still blocked, and why.
