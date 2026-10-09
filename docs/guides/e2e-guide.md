# End-to-End (E2E) Testing Guide

`native-gui` features a native, cross-platform end-to-end testing subsystem gated behind the `e2e` Cargo feature. It allows developers and automated agents to write user journey tests once and execute them against the headless `Mock` backend for rapid CI or directly against native platform backends (`Win32` on Windows, `GTK4` on Linux, and `Cocoa` on macOS).

Tests can run **in-process** using the strongly typed Rust API (`Driver`, `ScenarioRegistry`) or **out-of-process** via the line-delimited JSON-RPC remote driver protocol (`RemoteDriverServer`, `native-gui-mcp` tools).

---

## 1. Quickstart: Writing an In-Process Test Scenario

An in-process scenario creates an application shell, wraps it in a [`Driver`], and drives interactions:

```rust
use native_gui::backend::mock::MockBackend;
use native_gui::e2e::{Driver, Locator, ScenarioRegistry, WaitOptions};
use native_gui::ui::{LoopFlow, Ui};
use native_gui::widgets::{ContainerDirection, WidgetKind};
use std::time::Duration;

#[test]
fn test_login_flow() {
    let mut registry = ScenarioRegistry::new();

    registry.register_fn("user_login_success", |ctx| {
        // 1. Build application UI
        let mut ui = Ui::new(MockBackend::default());
        let window = ui.create(WidgetKind::Window, Some("Login App"))?;
        let container = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(container, ContainerDirection::Vertical)?;

        let username_input = ui.create(WidgetKind::TextInput, Some(""))?;
        let submit_button = ui.create(WidgetKind::Button, Some("Sign In"))?;
        let status_label = ui.create(WidgetKind::Label, Some("Please log in"))?;

        ui.attach(container, window)?;
        ui.attach(username_input, container)?;
        ui.attach(submit_button, container)?;
        ui.attach(status_label, container)?;
        ui.show(window)?;

        // 2. Set up event handler
        let driver = Driver::new(ui, move |ui, ev| {
            if let native_gui::events::UiEvent::Clicked { widget_id } = ev {
                if widget_id == submit_button {
                    ui.set_text(status_label, "Welcome, Alice!")?;
                }
            }
            Ok(LoopFlow::Continue)
        });
        ctx.set_driver(driver);

        // 3. Drive scenario
        ctx.step("Enter username", |d| {
            let input = d.expect_one(&Locator::kind(WidgetKind::TextInput))?;
            input.type_text(d, "Alice")?;
            Ok(())
        })?;

        ctx.step("Click sign in", |d| {
            let btn = d.expect_one(&Locator::text("Sign In"))?;
            btn.click(d)?;
            Ok(())
        })?;

        ctx.step("Verify welcome message", |d| {
            let label = d.expect_one(&Locator::text("Welcome, Alice!"))?;
            assert!(label.is_visible(d)?);
            Ok(())
        })?;

        Ok(())
    });

    let report = registry.run_all();
    assert_eq!(report.failed(), 0);
}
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
  let options = WaitOptions::new(Duration::from_secs(5));
  let element = driver.wait_for(&Locator::text("Job Completed"), options)?;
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
let report = registry.run_all();
let junit_xml = report.to_junit_xml();
let json_str = report.to_json();
```

---

## 5. Visual Assertions & Golden Image Comparison

`native-gui-e2e` includes dependency-free RGBA image comparison and PNG encoding:

```rust
use native_gui::e2e::{CaptureTarget, ImageDiffOptions, MaskRect};

// 1. Capture current viewport
let current = driver.screenshot(CaptureTarget::Viewport)?;

// 2. Load expected baseline
let baseline = native_gui::e2e::CaptureImage::load_png("tests/goldens/dialog_baseline.png")?;

// 3. Diff with options and exclusion masks
let options = ImageDiffOptions {
    tolerance: 2,               // Channel difference allowance (0-255)
    max_mismatched_ratio: 0.005, // 0.5% pixel mismatch threshold
    diff_output_path: Some("target/diffs/dialog_diff.png".into()),
    diff_mask: vec![
        MaskRect { x: 500, y: 10, width: 80, height: 20 }, // Mask out clock/timer
    ],
};

let result = current.diff(&baseline, &options)?;
assert!(result.is_match, "Visual regression detected: {} pixels mismatched", result.mismatched_pixels);
```

---

## 6. Out-of-Process Remote Driver Protocol

Applications can embed [`RemoteDriverServer`] to allow external tools (Python, Node.js, CLI scripts, MCP agents) to drive the GUI out-of-process.

### Starting the Server

```rust
use native_gui::e2e::{Driver, RemoteDriverServer};

// Create driver around your app's UI and loop
let driver = Driver::new(ui, handler);

// Configure server with an optional security session token
let mut server = RemoteDriverServer::new(driver)
    .with_token("session-secret-token");

// Serve requests over stdio (standard input/output)
server.serve_stdio()?;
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
- name: Run GTK native E2E contract (B-911)
  if: matrix.backend == 'gtk'
  run: xvfb-run -a cargo test -p native-gui --features gtk-backend,e2e --test gtk_contracts -- --nocapture

# Windows Native Win32 Run
- name: Run Win32 E2E Scenarios
  run: cargo test --features "e2e,windows-backend" --test e2e_reference_suites
  env:
    NATIVE_GUI_E2E_BACKEND: win32
```

  The GTK step above is wired in `.github/workflows/ci.yml` and passed locally on
  2026-10-05 under WSL Ubuntu-24.04, GTK 4.14.5 and Xvfb after B-909/B-918 repairs.
  Its single `gtk_native_contracts` test runs native invariants and the
  `e2e_native_actions_use_signals_and_live_readback` helper on one thread to avoid
  GTK main-context initialization races. The helper prints its named pass result;
  do not use its name as a Cargo test filter. This proves semantic native
  click/type/check and live readback, not hardware input or full native parity.
  The Win32 reference-suite snippet remains an integration example, not evidence
  that this GTK contract or the repository CI runs Win32 native reference suites.
