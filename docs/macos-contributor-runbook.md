# macOS Contributor Runbook

This is the execution plan for a contributor with access to a real macOS host. It is intentionally operational: run the lanes in order, capture evidence before closing a Cocoa backlog row, and keep compile-only results separate from AppKit runtime results.

## 1. Host Setup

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

## 2. Establish A Clean Baseline

From a fresh checkout or a clean worktree:

```bash
git status --short
python scripts/check_backlog.py
python scripts/check_book.py
cargo test
cargo check --examples
```

Record the commit, macOS version, Xcode version, Rust version, and display scale in the evidence log. Do not attribute pre-existing failures to the Cocoa change under test.

## 3. Cross-Target Compile Lane

Run the compile-only checks before opening a native window:

```bash
cargo check --target aarch64-apple-darwin --lib --features cocoa-backend
cargo check --target aarch64-apple-darwin --examples --features cocoa-backend
cargo clippy --target aarch64-apple-darwin --all-targets --features cocoa-backend -- -D warnings
```

These checks catch Rust type errors, feature-gate mistakes, missing trait methods, and invalid AppKit binding calls. They do not prove linking, selector behavior, event delivery, layout, accessibility, or visual output.

Keep the host regression lane green as well:

```bash
cargo test
cargo check --examples
cargo test --examples
```

## 4. Native Smoke Order

Run the smallest smoke first, then widen the surface. Keep one process per smoke and close every window before the next scenario.

1. **Bootstrap:** create/show/close a `Window`; verify the process exits without a stranded AppKit event loop.
2. **Core controls:** create `Button`, `Label`, `TextInput`, `Checkbox`, and `RadioButton`; verify visible labels, checked state, enabled state, size, position, tooltip, and activation.
3. **Events:** click a button, toggle controls, edit text, submit text with Return, resize the window, and close it. Record the exact `UiEvent` sequence.
4. **Collections:** run `gui_widget_list_view`, `gui_widget_data_list`, `gui_widget_tree_view`, and `gui_widget_data_grid`. Verify populated rows, selection, activation, multi-selection, and row drag/drop.
5. **Dialogs and menus:** run the file chooser, alert/confirm, menu, clipboard, and context-menu flows. Verify cancel paths as well as successful paths.
6. **Canvas and images:** verify scene paint, replacement, resize, background, and typed unsupported paths. Do not treat a stored scene or a successful `set_*` call as paint evidence.
7. **Accessibility:** read back accessible name, description, role, and state after creation and after a live setter update. Run VoiceOver checks for at least one button, text field, collection, and canvas.

The current high-risk smoke is the table bridge. AppKit selectors for `NSTableView`/`NSOutlineView` are compile-valid but can still be wired incorrectly at runtime.

## 5. Table-Bridge Smoke Checklist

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

## 6. Screenshot Evidence

Use the repository capture script only after the focused smoke is green:

```bash
bash scripts/capture_macos_screenshots.sh
python scripts/update_screenshot_gallery.py --verify
```

For a focused capture, use the script's example/filter options documented by `--help`. Inspect the actual PNGs for:

- native control affordances, not merely labels drawn by the app;
- correct table/tree rows and selection state;
- no clipped text, blank panes, stale data, or wrong-window contamination;
- correct window ownership and close behavior;
- no personal files or machine-specific paths in gallery assets.

Store temporary captures under `target/`, never directly over committed assets during investigation. Refresh committed screenshots only after visual inspection and gallery verification.

## 7. Backlog Closure Protocol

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

## 8. Failure Triage

- **`failed to find tool cc` or SDK/framework errors:** fix Xcode Command Line Tools and SDK selection before changing Rust code.
- **Cross-target check fails but host tests pass:** inspect the macOS-gated module and feature dependencies; do not infer a runtime defect.
- **Process hangs after the last window closes:** inspect the AppKit pump, delegate teardown, and retained target/delegate objects.
- **Events arrive twice or after removal:** inspect target/delegate retention and registry cleanup before changing shared event semantics.
- **Rows render empty but setters return `Ok`:** treat as a native smoke failure; inspect data-source/delegate selectors and model ownership.
- **Screenshot differs only in font or scale:** record the display scale and system appearance first; do not loosen assertions until the difference is classified.

## 9. Required Handoff

At the end of a macOS session, leave:

- the exact commit and tool versions;
- commands and exit codes;
- native smoke scenario names;
- screenshot/evidence artifact paths;
- known failures with reproduction commands;
- the next backlog row or explicit blocker.

The authoritative matrix remains `docs/testing-matrix.md`; this runbook explains how to execute its Cocoa lane and how to make an honest backlog decision.
