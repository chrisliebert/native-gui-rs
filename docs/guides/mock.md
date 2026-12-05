# Mock (Headless) Backend

`MockBackend` is the in-memory backend used for tests. It keeps a full widget
tree and event queue, but it never opens a window or talks to a display
server. That is why the `mock_*` examples and most of the unit tests can run
in CI on Linux, Windows and macOS in milliseconds.

It is on by default through the `mock` feature. A lean `--no-default-features`
build can leave it out; you then have to select a backend explicitly.

The crate is `crates/native-gui-mock/`.

## What It Is Good For

- Deterministic tests of layout, property changes, menus, dialogs and event
  flows, without Xvfb, a GPU or a desktop session.
- The `mock_*` walkthroughs, which are `main()` programs that drive a
  scenario and print PASS or FAIL. CI runs the full set on Linux with
  `bash scripts/run_mock_widget_examples.sh`.
- The e2e helpers (the `e2e` feature) that click, type and read back widget
  state. See the [E2E guide](e2e-guide.md).

It models the widget graph and the events an app would see. It does not
prove that a pixel was drawn by Win32, GTK or AppKit; the native backends
and their smoke scripts do that.

## Running It

```bash
# default features already include mock
cargo test
cargo run --example mock_todo_board

# CI-equivalent walkthroughs (Linux Mock cell)
bash scripts/run_mock_widget_examples.sh
```

The Mock cells in CI are `mock-ubuntu`, `mock-windows` and `mock-macos`
([testing matrix](../quality/testing-matrix.md)). They run the test suite and
example checks; the Ubuntu cell also runs the walkthrough script and the e2e
suites.

Optional features such as `webview` and `property-grid` have in-memory
implementations here so those widgets can be tested without a browser engine
or a native grid control.
