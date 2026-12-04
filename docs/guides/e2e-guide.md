# End-to-End (E2E) Testing Guide

`native-gui` features a native, cross-platform end-to-end testing subsystem gated behind the `e2e` Cargo feature. It allows developers and automated agents to write user journey tests once and execute them against the headless `Mock` backend for rapid CI or directly against native platform backends (`Win32` on Windows, `GTK4` on Linux, and `Cocoa` on macOS).

Tests can run **in-process** using the strongly typed Rust API (`Driver`, `ScenarioRegistry`) or **out-of-process** via the line-delimited JSON-RPC remote driver protocol (`RemoteDriverServer`, `native-gui-mcp` tools).

---

## 1. Quickstart: Writing an In-Process Test Scenario

An in-process test builds the application UI on the headless Mock backend,
wraps it in a [`Driver`] together with the app's event handler, and drives it
through [`Locator`] queries. Enable the `e2e` feature in your
`[dev-dependencies]` (`native-gui = { version = "1.0", features = ["e2e"] }`). Until 1.0 is on crates.io, use `git = "https://github.com/chrisliebert/native-gui-rs"` in place of `version = "1.0"`.

> This snippet is compiled by `cargo test --doc --features e2e` in CI, so it
> tracks the real API. In your own `tests/*.rs` file, put `#[test]` on the
> function instead of calling it from `main`.

```rust
use native_gui::e2e::{Driver, Locator};
use native_gui::prelude::*;

fn login_flow() -> GuiResult<()> {
    // 1. Build the application UI.
    let mut ui = Ui::new(MockBackend::default());
    let window = ui.create(WidgetKind::Window, Some("Login App"))?;
    let column = ui.create(WidgetKind::Container, None)?;
    ui.set_container_direction(column, ContainerDirection::Vertical)?;
    let username = ui.create(WidgetKind::TextInput, Some(""))?;
    let submit = ui.create(WidgetKind::Button, Some("Sign In"))?;
    let status = ui.create(WidgetKind::Label, Some("Please log in"))?;
    ui.attach(window, column)?; // attach(parent, child)
    ui.attach(column, username)?;
    ui.attach(column, submit)?;
    ui.attach(column, status)?;
    ui.show(window)?;

    // 2. Wrap it in a Driver with the app's event handler.
    let mut driver = Driver::new(ui, move |ui: &mut Ui<MockBackend>, event| {
        if let UiEvent::Clicked { widget_id } = event {
            if widget_id == submit {
                let name = ui.text(username)?.to_owned();
                ui.set_text(status, &format!("Welcome, {name}!"))?;
            }
        }
        Ok(LoopFlow::Continue)
    });

    // 3. Drive the journey like a user would.
    let input = driver.expect_one(&Locator::kind(WidgetKind::TextInput))?;
    input.type_text(&mut driver, "Alice")?;
    driver.expect_one(&Locator::text("Sign In"))?.click(&mut driver)?;

    // 4. Assert on what the user sees.
    let label = driver.expect_one(&Locator::text("Welcome, Alice!"))?;
    assert!(label.is_visible(&driver)?);
    assert_eq!(driver.ui().text(status)?, "Welcome, Alice!");
    Ok(())
}
# fn main() { login_flow().unwrap(); }
```

### Named scenarios and reports: `ScenarioRegistry`

[`ScenarioRegistry`] runs named scenarios on a fresh Mock `Driver` each, records
the steps and events, writes failure artifacts, and produces a JUnit/JSON
[`HarnessReport`]. The scenario builds its UI through `ctx.driver.ui_mut()`;
the registry's handler only records events (read them with `ctx.events()`), so
put app logic you want exercised in a plain `Driver` test as above.

```rust
use native_gui::e2e::{Locator, ScenarioRegistry};
use native_gui::prelude::*;

fn scenarios() {
    let mut registry = ScenarioRegistry::new();
    registry.register_fn("search_box_accepts_typing", |ctx| {
        let ui = ctx.driver.ui_mut();
        let window = ui.create(WidgetKind::Window, Some("Search"))?;
        let query = ui.create(WidgetKind::TextInput, Some(""))?;
        ui.attach(window, query)?;
        ui.show(window)?;

        ctx.step("type a query");
        let input = ctx.driver.expect_one(&Locator::kind(WidgetKind::TextInput))?;
        input.type_text(ctx.driver, "rust gui")?;

        ctx.step("the input holds the query");
        assert_eq!(input.text(ctx.driver)?, "rust gui");
        assert!(ctx
            .events()
            .iter()
            .any(|event| matches!(event, UiEvent::TextChanged { .. })));
        Ok(())
    });

    let report = registry.run_all();
    assert_eq!(report.failed(), 0, "{}", report.to_json());
}
# fn main() { scenarios(); }
```

---

## 2. Locators and Element Queries

The [`Locator`] API provides rich criteria to find elements in the widget graph:

```rust
use native_gui::e2e::Locator;
use native_gui::widgets::WidgetKind;
use native_gui::access::AccessibleRole;

// By widget kind
let btn_loc = Locator::kind(WidgetKind::Button);

// By text content
let save_loc = Locator::text("Save Document");

// By accessibility role and label
let role_loc = Locator::role(AccessibleRole::Button, "Submit");

// By automation name or test ID
let id_loc = Locator::name("submit_btn");
let tid_loc = Locator::test_id("primary-cta");

// Structural relations
let child_loc = Locator::text("Confirm").child_of(Locator::window());
let descendant_loc = Locator::kind(WidgetKind::Button)
    .descendant_of(Locator::kind(WidgetKind::Container));

// Compound locators
let compound_loc = Locator::kind(WidgetKind::Button).with_text("OK");
```

---

## 3. Auto-Wait and Readiness Semantics

Real native controls may transition states asynchronously. `Driver` enforces readiness before performing input actions:

- **Visibility & Enabled Checks**: An action errors if a target widget or any of its parents is hidden or disabled.
- **Readiness Wait**: `driver.click()` and `driver.type_text()` auto-wait up to `driver.action_timeout()` for the target widget to become actionable.
- **Modal Blocking**: If a modal dialog is active (`driver.set_active_modal(Some(id))`), actions targeting non-modal widgets fail with a typed readiness error until the modal closes.
- **Explicit Waits**:
  ```rust
  # use native_gui::prelude::*;
  # use native_gui::e2e::*;
  # use std::time::Duration;
  # fn demo() -> GuiResult<()> {
  # let mut ui = Ui::new(MockBackend::default());
  # let window = ui.create(WidgetKind::Window, Some("Demo"))?;
  # let done = ui.create(WidgetKind::Label, Some("Job Completed"))?;
  # ui.attach(window, done)?;
  # ui.show(window)?;
  # let mut driver = Driver::new(ui, |_ui: &mut Ui<MockBackend>, _event| Ok(LoopFlow::Continue));
  let options = WaitOptions::new(Duration::from_secs(5));
  let element = driver.wait_for(&Locator::text("Job Completed"), options)?;
  # Ok(())
  # }
  # fn main() { demo().unwrap(); }
  ```

---

## 4. Failure Artifacts & Diagnostic Logging

When any scenario executed by [`ScenarioRegistry`] fails, the harness automatically generates a comprehensive diagnostic bundle under `target/native-gui-e2e/<scenario_name>/`:

1. `screenshot.png`: Full raster snapshot of the application viewport at the moment of failure.
2. `widget_tree.txt`: Formatted dump of the full widget hierarchy, showing IDs, bounds, texts, and enabled/visible flags.
3. `events.log`: Chronological event journal recording all events delivered up to the point of failure.
4. `error.txt`: Exact error description along with numbered steps completed before failure.

Reports can be exported to JSON or JUnit XML for CI ingestion:
```rust
# use native_gui::e2e::ScenarioRegistry;
# let registry = ScenarioRegistry::new();
let report = registry.run_all();
let junit_xml = report.to_junit_xml();
let json_str = report.to_json();
```

---

## 5. Visual Assertions & Golden Image Comparison

`native-gui-e2e` includes dependency-free RGBA image comparison and PNG encoding:

```rust
# fn demo(driver: &mut native_gui::e2e::Driver<native_gui::backend::mock::MockBackend, native_gui::e2e::MockLoopHandler>) -> native_gui::error::GuiResult<()> {
use native_gui::e2e::{CaptureImage, CaptureTarget, ImageDiffOptions, Locator};

// 1. Capture current viewport
let current = driver.screenshot(CaptureTarget::Viewport)?;

// 2. Load expected baseline
let baseline = CaptureImage::load_png("tests/goldens/dialog_baseline.png")?;

// 3. Diff with options and exclusion masks
let options = ImageDiffOptions::new()
    .with_tolerance(2)                    // channel difference allowance (0-255)
    .with_max_mismatch_percent(0.5)       // up to 0.5% of pixels may differ
    .with_mask_rect(500, 10, 80, 20)      // mask out a clock/timer
    .with_mask_element(Locator::text("Elapsed: 00:01")) // or a widget, by locator
    .with_diff_output_dir("target/diffs");

let result = current.diff(&baseline, &options)?;
assert!(
    result.is_match(),
    "Visual regression detected: {} pixels mismatched",
    result.mismatched_pixels()
);
# Ok(())
# }
# fn main() {}
```

---

## 6. Out-of-Process Remote Driver Protocol

Applications can embed [`RemoteDriverServer`] to allow external tools (Python, Node.js, CLI scripts, MCP agents) to drive the GUI out-of-process.

### Starting the Server

```rust
# use native_gui::prelude::*;
# fn demo(ui: Ui<MockBackend>, handler: native_gui::e2e::MockLoopHandler) -> Result<(), Box<dyn std::error::Error>> {
use native_gui::e2e::{Driver, RemoteDriverServer};

// Create driver around your app's UI and loop
let driver = Driver::new(ui, handler);

// Configure server with an optional security session token
let mut server = RemoteDriverServer::new(driver)
    .with_token("session-secret-token");

// Serve requests over stdio (standard input/output)
server.serve_stdio()?;
# Ok(())
# }
# fn main() {}
```

### JSON Protocol Commands

The server accepts newline-delimited JSON or JSON-RPC 2.0 requests:

| Command | Arguments | Returns | Description |
|---|---|---|---|
| `FindWidget` | `locator: RemoteLocator` | `RemoteFindResult` | Finds a widget; returns found, ID, text, kind, bounds, enabled, visible. |
| `Click` | `locator: RemoteLocator` or `widget_id: u64` | `RemoteActionResult` | Clicks the target widget after readiness auto-wait. |
| `Fill` | `locator: RemoteLocator` or `widget_id: u64`, `text: string` | `RemoteActionResult` | Types text into the target input or text area. |
| `Screenshot` | optional `target`, optional `path` | `RemoteScreenshotResult` | Captures image; returns dimensions and base64-encoded PNG. |
| `DumpTree` | none | `RemoteTreeResult` | Returns formatted hierarchy and array of all widget nodes. |
| `Close` | optional `locator` or `widget_id` | `RemoteActionResult` | Closes specified or active window/modal surface. |
| `Ping` | none | `{"pong": true}` | Healthcheck ping. |

### JSON-RPC 2.0 Example

**Request:**
```json
{
  "jsonrpc": "2.0",
  "id": 1,
  "method": "FindWidget",
  "params": {
    "locator": {
      "kind": "Button",
      "text": "Sign In"
    }
  },
  "token": "session-secret-token"
}
```

**Response:**
```json
{
  "jsonrpc": "2.0",
  "id": 1,
  "result": {
    "found": true,
    "widget_id": 42,
    "kind": "Button",
    "text": "Sign In",
    "bounds": { "x": 120, "y": 240, "width": 100, "height": 32 },
    "enabled": true,
    "visible": true
  }
}
```

---

## 7. MCP Agent Tooling Integration

The `native-gui-mcp` stdio server exposes dedicated tools for AI pair-programming agents:

- `e2e_run`: Runs an E2E suite headlessly using `cargo test --features e2e`. Pass
  `"suite": "reference"` to target `apps/native-gui-examples/tests/e2e_reference_suites.rs` instead of the
  library unit suite (default `"lib"`). `scenario` is a cargo *test-name* filter —
  use a name from `e2e_scenarios`'s `tests` list. A filter that matches nothing is
  reported as `no_tests_matched: true` with a hint rather than a silent pass.
- `e2e_scenarios`: Lists runnable `#[test]` names (`tests`) plus the registry
  scenario names (`suites[].scenarios`) discovered from the library, harness, and
  reference suite sources, so an agent can find a runnable name without reading
  the tests.
- `e2e_screenshot`: Inspects or executes scenario screenshot failure artifacts.
- `e2e_tree`: Inspects the widget tree hierarchy from scenario artifacts.
- `e2e_artifacts`: Lists a scenario's artifact bundle (`screenshot.png`,
  `widget_tree.txt`, `events.log`, `error.txt`) and previews the error report and
  the recent event log tail — the fastest way to triage a failed run.

All artifact tools read from the harness artifacts root (`NATIVE_GUI_E2E_ARTIFACTS_DIR`
when set, otherwise `target/native-gui-e2e`), and run the scenario first only when no
bundle exists.

Example MCP CLI usage:
```console
# Discover runnable test names (tests) and registry scenario names (scenarios)
cargo run -p native-gui-mcp -- --tool e2e_scenarios

# Run a specific test headlessly (library suite, or the reference suite)
cargo run -p native-gui-mcp -- --tool e2e_run '{"scenario":"e2e_tests","backend":"mock"}'
cargo run -p native-gui-mcp -- --tool e2e_run '{"scenario":"e2e_reference_notepad_suite","suite":"reference"}'

# Inspect generated widget tree or the whole failure bundle
cargo run -p native-gui-mcp -- --tool e2e_tree '{"scenario":"login_flow"}'
cargo run -p native-gui-mcp -- --tool e2e_artifacts '{"scenario":"login_flow"}'
```

---

## 8. Backend Selection (`NATIVE_GUI_E2E_BACKEND`) & CI Matrix

E2E scenarios adapt automatically to the active backend specified by the `NATIVE_GUI_E2E_BACKEND` environment variable:

- `NATIVE_GUI_E2E_BACKEND=mock`: Headless in-memory test backend. Runs everywhere with zero display requirements.
- `NATIVE_GUI_E2E_BACKEND=gtk`: Native Linux GTK4 backend. Requires `libgtk-4-dev` and a display server (or `Xvfb`).
- `NATIVE_GUI_E2E_BACKEND=win32`: Native Windows Win32 backend. Requires Windows host (`windows-latest` in CI).
- `NATIVE_GUI_E2E_BACKEND=cocoa`: Native macOS Cocoa/AppKit backend. Requires macOS host (`macos-latest` in CI).

In GitHub Actions workflows:
```yaml
# Linux Headless GTK Run
- name: Run GTK native E2E contract
  if: matrix.backend == 'gtk'
  run: xvfb-run -a cargo test -p native-gui --features gtk-backend,e2e --test gtk_contracts -- --nocapture

# Windows Native Win32 Run
- name: Run Win32 E2E Scenarios
  run: cargo test --features "e2e,windows-backend" --test e2e_reference_suites
  env:
    NATIVE_GUI_E2E_BACKEND: win32
```

  The GTK step above is wired in `.github/workflows/ci.yml` and passed locally on
  2026-10-05 under WSL Ubuntu-24.04, GTK 4.14.5 and Xvfb.
  Its single `gtk_native_contracts` test runs native invariants and the
  `e2e_native_actions_use_signals_and_live_readback` helper on one thread to avoid
  GTK main-context initialization races. The helper prints its named pass result;
  do not use its name as a Cargo test filter. This proves semantic native
  click/type/check and live readback, not hardware input or full native parity.
  The Win32 reference-suite snippet remains an integration example, not evidence
  that this GTK contract or the repository CI runs Win32 native reference suites.
