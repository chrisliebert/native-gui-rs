# End-to-End Testing Framework

`native-gui` ships an end-to-end (E2E) testing framework behind the `e2e`
Cargo feature. A test builds a real `Ui`, hands it to a `Driver` together with
the application's event handler, and then finds widgets and acts on them the way
a user would: click a button, type into a field, tick a checkbox, read back what
the screen shows. The same test code runs on the headless Mock backend and, for
the operations a native backend supports, on GTK, Win32 and Cocoa.

This page explains how the framework is put together and why. For a hands-on
introduction with runnable snippets, start with the
[E2E testing guide](../guides/e2e-guide.md).

## Design Principles

- **In-process first.** The driver owns the `Ui` and the event handler in the
  test's own process and thread. There is no accessibility bridge, no
  screen-scraping and no separate automation server to keep in sync.
- **One API, accurate results.** Every action and readback is an
  `Operation`. Before it runs, the driver asks the backend whether that
  operation is supported for that widget. If it is not, the call fails with
  `GuiError::UnsupportedWidget` instead of quietly editing the shared model and
  pretending the native control was used.
- **Input fidelity is visible.** A supported operation reports the
  `InputMode` it uses: `Simulated` (Mock and TUI), `SemanticNative` (the
  backend asks the native toolkit to perform the action, for example
  `BM_CLICK` on Win32 or the `clicked` signal on a GTK button) or `HardwareNative` (reserved for real
  OS input; no backend reports it today).
- **Bounded waits.** Every wait has a finite deadline, and actions are never
  replayed after a timeout, so a flaky step fails clearly rather than running
  twice.

## Where the Code Lives

| Piece | Location |
|---|---|
| `Operation`, `Capability`, `InputMode` and the `Backend::e2e_*` hooks | `crates/native-gui-core/src/ui.rs` |
| `Driver`, `Locator`, `Element`, waits, capture | `crates/native-gui-mock/src/e2e.rs` |
| Dialogs and secondary windows | `crates/native-gui-mock/src/e2e/dialog.rs` |
| Image comparison and baselines | `crates/native-gui-mock/src/e2e/visual.rs` |
| `ScenarioRegistry`, reports and artifacts | `crates/native-gui-mock/src/e2e/harness.rs` |
| Remote JSON driver | `crates/native-gui-mock/src/e2e/remote.rs` |
| Documentation gallery scenarios | `crates/native-gui-mock/src/e2e/gallery.rs` |
| Native adapters | the `e2e` feature of `native-gui-gtk`, `native-gui-win32` and `native-gui-cocoa` |
| TUI settle loop | `crates/native-gui-tui/src/e2e.rs` |

Applications use it through `native_gui::e2e`. Turning on `e2e` in the
`native-gui` crate also turns on the Mock backend and the `e2e` feature of
whichever native backend is selected, so `--features gtk-backend,e2e` gives you
the driver plus the GTK adapter. A plain `gtk-backend` build does not pull in
the driver or Mock; CI checks that.

## Driver, Sessions and Elements

`Driver::new(ui, handler)` takes ownership of the `Ui` and of the handler the
application would normally pass to its event loop. Tests can still reach the
UI through `driver.ui()` and `driver.ui_mut()` between steps.

Queries return `Element` values. An element is a lightweight handle to a widget
ID that also remembers which driver created it:

- Using an element with a different driver, or after its driver is gone,
  fails with an error instead of acting on whatever widget now has that ID.
- If the widget was removed, the call fails with `GuiError::WidgetNotFound`.
- Elements are not `Send`, because widgets belong to the UI thread.

Once the application handler returns `LoopFlow::Exit`, the session is over and
further actions report that the application has exited.

## Finding Widgets with Locators

A `Locator` combines one or more selectors with optional relations to other
locators. All selectors must match.

| Selector | Matches |
|---|---|
| `Locator::id(id)` | a specific `WidgetId` |
| `Locator::name(..)`, `Locator::test_id(..)` | a name or test ID bound with `driver.bind_name` or `driver.bind_test_id` |
| `Locator::role(role, label)` | an accessible role and label |
| `Locator::kind(kind)` | a `WidgetKind` |
| `Locator::text(..)` | the widget's exact text, as stored in the shared widget graph |
| `Locator::window()`, `Locator::dialog()`, `Locator::top_level()` | windows, dialogs, or any top-level surface |

Relations narrow the search: `child_of`, `descendant_of` and `in_window`. The
`with_*` methods add more selectors to an existing locator.

`find_all` returns every match. `find` returns zero or one match and fails if
the locator is ambiguous. `expect_one` requires exactly one. The driver never
picks "the first" of several matches, because that hides mistakes in a test.

## Capabilities and Input Modes

`driver.capability(&element, operation)` answers "can this backend do this
operation on this widget, and how?" without changing anything. The answer is
either `Capability::Supported { mode }` or `Capability::Unsupported { reason }`.

The driver first asks the backend's own `e2e_capability` hook. If the backend
does not claim the operation, the driver applies its own mapping for that
backend. Actions call the same check before they run, so an unsupported
operation fails before any side effect.

`Driver::with_input_mode(mode)` pins the fidelity a test requires. With
`InputMode::SemanticNative` pinned, an operation that is only available as
`Simulated` fails instead of falling back.

## Actions, Readiness and Waits

The `Element` methods are `click`, `type_text`, `check`, `press` (a key chord
such as `"Ctrl+S"`), `select`, `select_text`, `set_value`, `scroll`, `drag_to`
and `close`, plus the readbacks `text`, `is_checked`, `value`, `is_enabled`,
`is_visible` and `expect_text`.

Each action goes through the same steps:

1. **Capability check.** The operation must be supported, and must match the
   pinned input mode if there is one.
2. **Readiness auto-wait.** The widget and all of its ancestors must be visible
   and enabled, and the widget must not be blocked by an active modal surface
   (`driver.set_active_modal`). The driver pumps events while it waits, up to
   the action timeout (100 ms by default, change it with
   `with_action_timeout`).
3. **Perform the action** through the backend.
4. **Drain the resulting events** to the application handler. Events are
   delivered in slices of at most 64 events or 5 ms. If the queue does not
   drain within the action timeout (and never less than 5 seconds), the action
   fails with an `e2e.timeout` error and is not replayed.

For anything else, use explicit waits:

- `wait_for(&locator, options)` waits for a locator to match exactly once. An
  ambiguous match fails right away.
- `wait_until(options, |driver| ...)` re-checks a predicate.
- `pump()` delivers queued events without performing an action, which is useful
  when the application queues follow-up events of its own.

`WaitOptions` defaults to a 5 second timeout and a 10 ms poll interval. Sleeps
between checks are capped at 25 ms, and a zero poll interval is rejected.

## What Each Backend Supports

The table shows what the driver can do on each backend today. "Mock only" means
the action returns `UnsupportedWidget` on native backends.

| Operation | Mock | GTK | Win32 | Cocoa | TUI |
|---|---|---|---|---|---|
| `click` | Button, LinkLabel | Button | Button (`BM_CLICK`) | Button, LinkLabel | Button, LinkLabel |
| `type_text` | TextInput, TextArea | TextInput, TextArea, RichText | TextInput, TextArea | TextInput, TextArea, RichText | TextInput, TextArea |
| `check` / `is_checked` | Checkbox | Checkbox | Checkbox | Checkbox | Checkbox |
| `text` | any widget | Button and text widgets | Button, Label, Window, Checkbox, text widgets | Button, Label, Window, Checkbox, RadioButton, text widgets | any widget |
| `close` | windows and dialogs | — | Window (`WM_CLOSE`) | — | — |
| `press`, `select`, `select_text`, `set_value`, `scroll`, `drag_to` | Mock only | — | — | — | — |
| `screenshot` | rendered by Mock | native capture | native capture | native capture | use `TuiBackend::snapshot_rgba` |

Native actions are semantic: they go through the toolkit's own activation and
text APIs, so application signal handlers run as they would for a user, but
they do not move the mouse or type on the keyboard. Keyboard-layout, IME and
hardware-input behaviour are outside what this framework can show.

## Capture and Visual Comparison

`driver.screenshot(target)` returns an RGBA8 `CaptureImage`. Targets are a
window (`CaptureTarget::Window`), an element found by locator
(`CaptureTarget::Element`), the visible main window (`CaptureTarget::Viewport`)
or a backend-owned prompt such as a confirm or file dialog
(`CaptureTarget::Prompt(token)`).

- On Mock, the image comes from a deterministic built-in renderer, so no
  display is needed.
- On GTK, Win32 and Cocoa, the driver uses the backend's
  `capture_window_rgba` and `capture_widget_rgba`. Win32 window captures include
  the window frame. System prompts cannot be captured natively and return
  `GuiError::UnsupportedCapability`.

`CaptureImage::diff` and `compare_images` compare two images with an optional
per-channel tolerance, an allowed mismatch percentage and masked regions (a
rectangle or an element). `driver.expect_screenshot(name)` compares against a
baseline PNG stored per backend under `tests/e2e-baselines/<backend>/`
(override with `NATIVE_GUI_E2E_BASELINES_DIR`). Baselines are only written when
`NATIVE_GUI_E2E_UPDATE_BASELINES=1` is set, so updating one is always a
deliberate step. Failed comparisons write a diff image under
`target/native-gui-e2e/diffs/<backend>/`.

## Dialogs and Secondary Windows

`driver.windows()` and `driver.dialogs()` list top-level surfaces.
`find_dialog`, `expect_dialog` and `wait_for_dialog` return a `DialogHandle`,
and `find_in_window`, `expect_one_in_window` and `wait_for_in_window` scope a
search to one window. Confirm prompts that have no widget of their own are
tracked by the token `Ui::show_confirm_dialog` returns: on Mock,
`pending_confirm_requests()` lists them and `respond_confirm_dialog(token,
confirmed)` answers one.

## Scenario Harness

`ScenarioRegistry` runs named scenarios, each on a fresh Mock `Driver`, records
steps and events, and produces a `HarnessReport` that can be written as JUnit
XML or JSON. It runs on Mock only; native tests use `Driver` directly in
backend-specific test files.

Artifacts go to `target/native-gui-e2e/<scenario>/` (override with
`NATIVE_GUI_E2E_ARTIFACTS_DIR`):

- `screenshots/<name>.png` for named captures taken with `ctx.capture(..)`,
  kept whether the scenario passes or fails;
- `screenshot.png` and `widget_tree.txt`, written on failure and whenever the
  scenario took named captures;
- `events.log` and `error.txt`, written on failure or timeout.

The default scenario timeout is 30 seconds and the default step timeout is
5 seconds (`NATIVE_GUI_E2E_TIMEOUT_SECS`, `NATIVE_GUI_E2E_STEP_TIMEOUT_SECS`).
`NATIVE_GUI_E2E_BACKEND` names the backend a scenario asks for; the registry
only executes Mock.

## Remote Driver

`RemoteDriverServer` wraps a `Driver` and answers one request per line, in
either JSON-RPC 2.0 or a simpler line-delimited JSON form. It supports
`FindWidget`, `Click`, `Fill`, `Screenshot` (returned as base64 PNG),
`DumpTree`, `Close` and `Ping`. The server does not open a socket or listen on
anything by itself: the application decides which stream to feed it, for
example its own stdin and stdout. `with_token` makes every request carry a
matching session token. `RemoteDriverClient` is the matching client.

The `native-gui-mcp` tool exposes `e2e_run`, `e2e_scenarios`, `e2e_screenshot`,
`e2e_tree` and `e2e_artifacts` on top of the test suites and their artifacts;
see [tools/mcp/README.md](../../tools/mcp/README.md).

## The TUI Lane

The headless TUI backend (`crates/native-gui-tui`) draws into an in-memory
cell grid and needs no terminal or display. It supports the simulated
operations in the table above. Because there is no compositor, "settled" means
the harness has finished its own work: `native_gui_tui::e2e::settle` delivers
every queued event, flushes pending layout, and renders until two consecutive
cell grids are identical. Its default budget is 64 events, 8 render passes and
1000 ms; running out of any of them is an `e2e.timeout` error rather than a
partial frame. Captures from this lane are images of the cell grid, not of a
desktop window.

## How It Is Tested

- The Mock CI cells run `cargo test --features e2e`, which covers the driver's
  unit tests, the app scenarios in `apps/native-gui-examples/tests/*_e2e.rs`,
  the reference suites and `crates/native-gui/tests/e2e_gallery_scenarios.rs`.
- The `gtk-ubuntu` cell runs `cargo test --features gtk-backend,e2e` under
  Xvfb. `crates/native-gui/tests/gtk_contracts.rs` checks native click, text
  entry and checkbox actions with live readback.
- `crates/native-gui/tests/tui_contracts.rs` covers the TUI lane.
- The `win32-windows` and `cocoa-macos` cells build without the `e2e` feature,
  so the Win32 and Cocoa adapters are not run in CI.
- The guide's code samples are compiled by `cargo test -p native-gui --doc
  --features e2e`.

## Current Limits

- Only Mock implements `press`, `select`, `select_text`, `set_value`, `scroll`
  and `drag_to`.
- `ScenarioRegistry` executes Mock scenarios only.
- No backend performs hardware-level input.
- Native system prompts cannot be captured.
- The Win32 and Cocoa adapters have no CI run.

## Related Documents

- [E2E testing guide](../guides/e2e-guide.md)
- [Testing matrix](../quality/testing-matrix.md)
- [Test plan](../quality/test-plan.md)
