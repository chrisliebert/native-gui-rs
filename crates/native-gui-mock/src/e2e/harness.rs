//! E2E test harness, backend selection, scenario runner, and artifacts.
//!
//! Runs registered scenarios on Mock. Native backends use `Driver` directly.
//! Artifacts live in `target/native-gui-e2e/[scenario_name]/`:
//!
//! - `screenshots/<name>.png`: named captures a scenario took with
//!   [`ScenarioContext::capture`] at any step, for example a dialog that only
//!   appears after a click. They are kept whether the scenario passes or fails.
//! - `screenshot.png`: the viewport at the end of the run, written on failure
//!   and whenever the scenario took named captures.
//! - `widget_tree.txt`: the widget hierarchy, under the same rule.
//! - `events.log` and `error.txt`: written on failure or timeout.

use std::cell::RefCell;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};

use crate::e2e::{CaptureTarget, DialogHandle, Driver, Locator};
use crate::MockBackend;
use native_gui_core::error::{GuiError, GuiResult};
use native_gui_core::events::UiEvent;
use native_gui_core::ui::{Backend, LoopFlow, Ui};
use native_gui_core::widgets::{WidgetId, WidgetKind, WidgetSpec};

/// Boxed event-loop handler owned by a Mock [`Driver`] during scenario runs.
pub type MockLoopHandler = Box<dyn FnMut(&mut Ui<MockBackend>, UiEvent) -> GuiResult<LoopFlow>>;

/// Boxed scenario body executed with a [`ScenarioContext`].
pub type ScenarioRunFn = Box<dyn Fn(&mut ScenarioContext) -> GuiResult<()>>;

/// Available backend implementation types for E2E scenario execution.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BackendType {
    /// In-memory headless Mock backend (always available).
    Mock,
    /// Native Linux GTK4 backend.
    Gtk,
    /// Native Windows Win32 backend.
    Win32,
    /// Native macOS Cocoa backend.
    Cocoa,
}

impl BackendType {
    /// Returns the canonical lowercase string identifier.
    pub const fn as_str(&self) -> &'static str {
        match self {
            BackendType::Mock => "mock",
            BackendType::Gtk => "gtk",
            BackendType::Win32 => "win32",
            BackendType::Cocoa => "cocoa",
        }
    }

    /// Determines the active backend from the `NATIVE_GUI_E2E_BACKEND` environment variable,
    /// falling back to the compile-time platform default.
    pub fn from_env() -> Self {
        std::env::var("NATIVE_GUI_E2E_BACKEND")
            .ok()
            .and_then(|val| Self::from_name(&val))
            .unwrap_or_else(Self::platform_default)
    }

    pub(super) fn from_name(name: &str) -> Option<Self> {
        match name.trim().to_ascii_lowercase().as_str() {
            "mock" => Some(Self::Mock),
            "gtk" | "gtk4" => Some(Self::Gtk),
            "win32" | "windows" => Some(Self::Win32),
            "cocoa" | "macos" | "appkit" => Some(Self::Cocoa),
            _ => None,
        }
    }

    /// Returns the backend implemented by `ScenarioRegistry`.
    pub fn platform_default() -> Self {
        BackendType::Mock
    }

    /// Returns `true` if `ScenarioRegistry` can execute this backend.
    pub fn is_available(&self) -> bool {
        matches!(self, BackendType::Mock)
    }
}

/// Execution status of an E2E scenario.
#[derive(Debug, Clone, PartialEq)]
pub enum ScenarioStatus {
    /// Scenario completed successfully.
    Passed,
    /// Scenario failed with an error message.
    Failed(String),
    /// Scenario exceeded its configured timeout.
    TimedOut(Duration),
    /// Scenario was skipped.
    Skipped(String),
}

/// Result of executing a single scenario.
#[derive(Debug, Clone)]
pub struct ScenarioResult {
    /// Name of the scenario.
    pub name: String,
    /// Final execution status.
    pub status: ScenarioStatus,
    /// Wall-clock duration.
    pub duration: Duration,
    /// Steps logged during execution.
    pub steps: Vec<String>,
    /// Path to the artifacts directory, if anything was saved (failure,
    /// timeout, or a passing run that took named captures).
    pub artifacts_dir: Option<PathBuf>,
    /// Named captures the scenario saved under `screenshots/`, in order.
    pub captures: Vec<NamedCapture>,
}

/// One named screenshot saved by [`ScenarioContext::capture`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NamedCapture {
    /// Capture name; the file is `screenshots/<name>.png`.
    pub name: String,
    /// Full path of the saved PNG.
    pub path: PathBuf,
    /// Image width in pixels.
    pub width: u32,
    /// Image height in pixels.
    pub height: u32,
}

/// Subdirectory of a scenario's artifact directory that holds named captures.
pub const NAMED_CAPTURES_DIR: &str = "screenshots";

/// Checks a capture name: 1 to 96 ASCII letters, digits, `_` or `-`.
///
/// The name becomes a file stem inside the scenario's `screenshots/`
/// directory, so separators, `..`, and other path syntax are refused.
pub fn validate_capture_name(name: &str) -> GuiResult<()> {
    if name.is_empty() || name.len() > 96 {
        return Err(GuiError::Backend(format!(
            "e2e.capture: capture name must be 1 to 96 characters, got {name:?}"
        )));
    }
    if let Some(bad) = name
        .chars()
        .find(|c| !(c.is_ascii_alphanumeric() || *c == '_' || *c == '-'))
    {
        return Err(GuiError::Backend(format!(
            "e2e.capture: capture name {name:?} contains disallowed character {bad:?}; \
             use ASCII letters, digits, '_' or '-'"
        )));
    }
    Ok(())
}

impl ScenarioResult {
    /// Returns `true` if the scenario passed.
    pub fn is_pass(&self) -> bool {
        matches!(self.status, ScenarioStatus::Passed)
    }

    /// Returns `true` if the scenario failed or timed out.
    pub fn is_failure(&self) -> bool {
        matches!(
            self.status,
            ScenarioStatus::Failed(_) | ScenarioStatus::TimedOut(_)
        )
    }
}

/// Aggregate report of a full test suite run.
#[derive(Debug, Clone, Default)]
pub struct HarnessReport {
    /// Individual scenario results.
    pub results: Vec<ScenarioResult>,
    /// Total duration of all scenarios.
    pub total_duration: Duration,
}

impl HarnessReport {
    /// Total number of scenarios run.
    pub fn total(&self) -> usize {
        self.results.len()
    }

    /// Number of passing scenarios.
    pub fn passed(&self) -> usize {
        self.results.iter().filter(|r| r.is_pass()).count()
    }

    /// Number of failing scenarios.
    pub fn failed(&self) -> usize {
        self.results.iter().filter(|r| r.is_failure()).count()
    }

    /// Number of skipped scenarios.
    pub fn skipped(&self) -> usize {
        self.results
            .iter()
            .filter(|r| matches!(r.status, ScenarioStatus::Skipped(_)))
            .count()
    }

    /// Generates a standard JUnit XML report string.
    pub fn to_junit_xml(&self) -> String {
        let mut xml = String::new();
        xml.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
        let total_secs = self.total_duration.as_secs_f64();
        xml.push_str(&format!(
            "<testsuites tests=\"{}\" failures=\"{}\" skipped=\"{}\" time=\"{:.3}\">\n",
            self.total(),
            self.failed(),
            self.skipped(),
            total_secs
        ));
        xml.push_str(&format!(
            "  <testsuite name=\"native-gui-e2e\" tests=\"{}\" failures=\"{}\" skipped=\"{}\" time=\"{:.3}\">\n",
            self.total(),
            self.failed(),
            self.skipped(),
            total_secs
        ));

        for res in &self.results {
            let dur_secs = res.duration.as_secs_f64();
            xml.push_str(&format!(
                "    <testcase name=\"{}\" classname=\"native_gui.e2e\" time=\"{:.3}\"",
                escape_xml(&res.name),
                dur_secs
            ));
            match &res.status {
                ScenarioStatus::Passed => {
                    xml.push_str(" />\n");
                }
                ScenarioStatus::Failed(err) => {
                    xml.push_str(">\n");
                    xml.push_str(&format!(
                        "      <failure message=\"{}\">{}</failure>\n",
                        escape_xml(err),
                        escape_xml(err)
                    ));
                    xml.push_str("    </testcase>\n");
                }
                ScenarioStatus::TimedOut(dur) => {
                    xml.push_str(">\n");
                    xml.push_str(&format!(
                        "      <failure message=\"Timed out after {:.2}s\">Scenario timed out</failure>\n",
                        dur.as_secs_f64()
                    ));
                    xml.push_str("    </testcase>\n");
                }
                ScenarioStatus::Skipped(reason) => {
                    xml.push_str(">\n");
                    xml.push_str(&format!(
                        "      <skipped message=\"{}\" />\n",
                        escape_xml(reason)
                    ));
                    xml.push_str("    </testcase>\n");
                }
            }
        }

        xml.push_str("  </testsuite>\n");
        xml.push_str("</testsuites>\n");
        xml
    }

    /// Generates a simple JSON report string without external dependencies.
    pub fn to_json(&self) -> String {
        let mut json = String::new();
        json.push_str("{\n");
        json.push_str(&format!("  \"total\": {},\n", self.total()));
        json.push_str(&format!("  \"passed\": {},\n", self.passed()));
        json.push_str(&format!("  \"failed\": {},\n", self.failed()));
        json.push_str(&format!("  \"skipped\": {},\n", self.skipped()));
        json.push_str(&format!(
            "  \"total_duration_ms\": {},\n",
            self.total_duration.as_millis()
        ));
        json.push_str("  \"scenarios\": [\n");

        for (i, res) in self.results.iter().enumerate() {
            let comma = if i + 1 < self.results.len() { "," } else { "" };
            let (status_str, err_opt) = match &res.status {
                ScenarioStatus::Passed => ("passed", None),
                ScenarioStatus::Failed(e) => ("failed", Some(e.as_str())),
                ScenarioStatus::TimedOut(_) => ("timed_out", Some("timeout")),
                ScenarioStatus::Skipped(r) => ("skipped", Some(r.as_str())),
            };
            json.push_str("    {\n");
            json.push_str(&format!(
                "      \"name\": \"{}\",\n",
                escape_json(&res.name)
            ));
            json.push_str(&format!("      \"status\": \"{status_str}\",\n"));
            json.push_str(&format!(
                "      \"duration_ms\": {},\n",
                res.duration.as_millis()
            ));
            if let Some(err) = err_opt {
                json.push_str(&format!("      \"error\": \"{}\",\n", escape_json(err)));
            }
            if let Some(artifacts) = &res.artifacts_dir {
                json.push_str(&format!(
                    "      \"artifacts_dir\": \"{}\",\n",
                    escape_json(&artifacts.display().to_string())
                ));
            }
            if !res.captures.is_empty() {
                let names: Vec<String> = res
                    .captures
                    .iter()
                    .map(|c| format!("\"{}\"", escape_json(&c.name)))
                    .collect();
                json.push_str(&format!(
                    "      \"named_screenshots\": [{}],\n",
                    names.join(", ")
                ));
            }
            json.push_str(&format!("      \"steps_count\": {}\n", res.steps.len()));
            json.push_str(&format!("    }}{comma}\n"));
        }

        json.push_str("  ]\n");
        json.push_str("}\n");
        json
    }
}

fn escape_xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

fn escape_json(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
        .replace('\r', "\\r")
        .replace('\t', "\\t")
}

/// Harness configuration options for a test session.
#[derive(Debug, Clone)]
pub struct HarnessConfig {
    /// Preferred backend type.
    pub backend: BackendType,
    /// Maximum allowable run time per scenario.
    pub default_timeout: Duration,
    /// Maximum allowable time per step.
    pub step_timeout: Duration,
    /// Root directory for saving failure artifacts.
    pub artifacts_root: PathBuf,
}

impl Default for HarnessConfig {
    fn default() -> Self {
        let artifacts_root = std::env::var("NATIVE_GUI_E2E_ARTIFACTS_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|_| PathBuf::from("target/native-gui-e2e"));
        let default_timeout = std::env::var("NATIVE_GUI_E2E_TIMEOUT_SECS")
            .ok()
            .and_then(|s| s.parse::<u64>().ok())
            .map(Duration::from_secs)
            .unwrap_or_else(|| Duration::from_secs(30));
        let step_timeout = std::env::var("NATIVE_GUI_E2E_STEP_TIMEOUT_SECS")
            .ok()
            .and_then(|s| s.parse::<u64>().ok())
            .map(Duration::from_secs)
            .unwrap_or_else(|| Duration::from_secs(5));

        Self {
            backend: BackendType::from_env(),
            default_timeout,
            step_timeout,
            artifacts_root,
        }
    }
}

/// Context passed to a scenario during execution.
pub struct ScenarioContext<'a> {
    /// Name of the running scenario.
    pub name: &'a str,
    /// The active backend type.
    pub backend_type: BackendType,
    /// Test driver managing the UI and mock/native event loops.
    pub driver: &'a mut Driver<MockBackend, MockLoopHandler>,
    /// Chronological list of recorded events during this session.
    pub recorded_events: Rc<RefCell<Vec<UiEvent>>>,
    /// User-described steps executed in the scenario.
    pub steps: Vec<String>,
    artifacts_dir: PathBuf,
    captures: Vec<NamedCapture>,
}

impl<'a> ScenarioContext<'a> {
    /// Logs a test step description.
    pub fn step(&mut self, description: impl Into<String>) {
        self.steps.push(description.into());
    }

    /// Returns a copy of all recorded events delivered so far.
    pub fn events(&self) -> Vec<UiEvent> {
        self.recorded_events.borrow().clone()
    }

    /// Directory this scenario writes its artifacts to.
    pub fn artifacts_dir(&self) -> &Path {
        &self.artifacts_dir
    }

    /// Named captures saved so far, in the order they were taken.
    pub fn captures(&self) -> &[NamedCapture] {
        &self.captures
    }

    /// Takes a named screenshot of `target` now and saves it as
    /// `screenshots/<name>.png` in the scenario's artifact directory.
    ///
    /// Use it at any step, typically right after the click that opens a
    /// dialog, a secondary window, a picker, or another view that is not the
    /// main window at rest. The file is kept whether the scenario passes or
    /// fails. Taking the same name again replaces the earlier image.
    ///
    /// `name` must pass [`validate_capture_name`]. A target the backend
    /// cannot capture returns its error; nothing is written in its place.
    pub fn capture(&mut self, name: &str, target: CaptureTarget) -> GuiResult<NamedCapture> {
        validate_capture_name(name)?;
        let image = self.driver.screenshot(target)?;
        let dir = self.artifacts_dir.join(NAMED_CAPTURES_DIR);
        std::fs::create_dir_all(&dir).map_err(|err| {
            GuiError::Backend(format!(
                "e2e.capture: cannot create {}: {err}",
                dir.display()
            ))
        })?;
        let path = dir.join(format!("{name}.png"));
        image.save_png(&path)?;
        let capture = NamedCapture {
            name: name.to_owned(),
            path,
            width: image.width(),
            height: image.height(),
        };
        self.captures.retain(|existing| existing.name != name);
        self.captures.push(capture.clone());
        self.steps.push(format!("capture: {name}"));
        Ok(capture)
    }

    /// Captures the whole viewport (every visible window and dialog).
    pub fn capture_viewport(&mut self, name: &str) -> GuiResult<NamedCapture> {
        self.capture(name, CaptureTarget::Viewport)
    }

    /// Captures one top-level window or dialog widget.
    pub fn capture_window(&mut self, name: &str, window: WidgetId) -> GuiResult<NamedCapture> {
        self.capture(name, CaptureTarget::Window(window))
    }

    /// Captures a dialog found with [`Driver::find_dialog`] or
    /// [`Driver::dialogs`]. Confirm prompts, which have no widget, are
    /// captured through [`CaptureTarget::Prompt`].
    pub fn capture_dialog(&mut self, name: &str, dialog: &DialogHandle) -> GuiResult<NamedCapture> {
        match dialog.token() {
            Some(token) if self.driver.ui().widget(dialog.id()).is_none() => {
                self.capture(name, CaptureTarget::Prompt(token))
            }
            _ => self.capture(name, CaptureTarget::Window(dialog.id())),
        }
    }

    /// Captures a pending confirm or file-dialog prompt by its token.
    pub fn capture_prompt(&mut self, name: &str, token: u64) -> GuiResult<NamedCapture> {
        self.capture(name, CaptureTarget::Prompt(token))
    }

    /// Captures the single element `locator` resolves to.
    pub fn capture_element(&mut self, name: &str, locator: Locator) -> GuiResult<NamedCapture> {
        self.capture(name, CaptureTarget::Element(locator))
    }
}

/// A runnable test scenario.
pub struct Scenario {
    /// Unique scenario name.
    pub name: String,
    /// Optional documentation description.
    pub description: Option<String>,
    /// Per-scenario timeout.
    pub timeout: Option<Duration>,
    /// The test body closure.
    pub run_fn: ScenarioRunFn,
}

impl Scenario {
    /// Creates a new scenario with the specified name and body.
    pub fn new<F>(name: impl Into<String>, run_fn: F) -> Self
    where
        F: Fn(&mut ScenarioContext) -> GuiResult<()> + 'static,
    {
        Self {
            name: name.into(),
            description: None,
            timeout: None,
            run_fn: Box::new(run_fn),
        }
    }

    /// Sets an optional description for the scenario.
    pub fn with_description(mut self, desc: impl Into<String>) -> Self {
        self.description = Some(desc.into());
        self
    }

    /// Sets a custom timeout for this scenario.
    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = Some(timeout);
        self
    }
}

/// Registry and runner for E2E test scenarios.
#[derive(Default)]
pub struct ScenarioRegistry {
    scenarios: Vec<Scenario>,
    config: HarnessConfig,
}

impl ScenarioRegistry {
    /// Creates an empty registry with default harness configuration.
    pub fn new() -> Self {
        Self::default()
    }

    /// Replaces the harness configuration.
    pub fn with_config(mut self, config: HarnessConfig) -> Self {
        self.config = config;
        self
    }

    /// Registers a scenario.
    pub fn register(&mut self, scenario: Scenario) {
        self.scenarios.push(scenario);
    }

    /// Registers a scenario by name and body closure.
    pub fn register_fn<F>(&mut self, name: impl Into<String>, run_fn: F)
    where
        F: Fn(&mut ScenarioContext) -> GuiResult<()> + 'static,
    {
        self.register(Scenario::new(name, run_fn));
    }

    /// Returns the number of registered scenarios.
    pub fn len(&self) -> usize {
        self.scenarios.len()
    }

    /// Returns `true` if no scenarios are registered.
    pub fn is_empty(&self) -> bool {
        self.scenarios.is_empty()
    }

    /// Runs all registered scenarios and returns an aggregate report.
    pub fn run_all(&self) -> HarnessReport {
        self.run_filtered("")
    }

    /// Runs all scenarios whose name contains `filter`.
    pub fn run_filtered(&self, filter: &str) -> HarnessReport {
        let started = Instant::now();
        let mut results = Vec::new();

        for scenario in &self.scenarios {
            if !filter.is_empty() && !scenario.name.contains(filter) {
                continue;
            }

            let res = self.run_single_scenario(scenario);
            results.push(res);
        }

        HarnessReport {
            results,
            total_duration: started.elapsed(),
        }
    }

    fn run_single_scenario(&self, scenario: &Scenario) -> ScenarioResult {
        let start = Instant::now();
        let timeout = scenario.timeout.unwrap_or(self.config.default_timeout);

        if !self.config.backend.is_available() {
            return ScenarioResult {
                name: scenario.name.clone(),
                status: ScenarioStatus::Failed(format!(
                    "e2e.unsupported_backend: ScenarioRegistry supports Mock only; \
                     use Driver with a native backend for {}",
                    self.config.backend.as_str()
                )),
                duration: start.elapsed(),
                steps: Vec::new(),
                artifacts_dir: None,
                captures: Vec::new(),
            };
        }

        let artifacts_dir = self.config.artifacts_root.join(&scenario.name);
        clear_stale_artifacts(&artifacts_dir);

        let ui = Ui::new(MockBackend::default());
        let events = Rc::new(RefCell::new(Vec::new()));
        let events_clone = Rc::clone(&events);

        let mut driver = Driver::new(
            ui,
            Box::new(move |_ui: &mut Ui<MockBackend>, event: UiEvent| {
                events_clone.borrow_mut().push(event);
                Ok(LoopFlow::Continue)
            }) as MockLoopHandler,
        );
        driver = driver.with_action_timeout(self.config.step_timeout);

        let mut ctx = ScenarioContext {
            name: &scenario.name,
            backend_type: self.config.backend,
            driver: &mut driver,
            recorded_events: Rc::clone(&events),
            steps: Vec::new(),
            artifacts_dir,
            captures: Vec::new(),
        };

        let result = (scenario.run_fn)(&mut ctx);
        let duration = start.elapsed();

        if duration > timeout {
            let artifacts_dir = self.save_artifacts(
                &scenario.name,
                ctx.driver,
                &events.borrow(),
                &ctx.steps,
                &format!("Timed out after {:.2}s", duration.as_secs_f64()),
            );
            return ScenarioResult {
                name: scenario.name.clone(),
                status: ScenarioStatus::TimedOut(duration),
                duration,
                steps: ctx.steps,
                artifacts_dir: Some(artifacts_dir),
                captures: ctx.captures,
            };
        }

        match result {
            Ok(()) => {
                let artifacts_dir = if ctx.captures.is_empty() {
                    None
                } else {
                    Some(self.save_capture_context(&scenario.name, ctx.driver))
                };
                ScenarioResult {
                    name: scenario.name.clone(),
                    status: ScenarioStatus::Passed,
                    duration,
                    steps: ctx.steps,
                    artifacts_dir,
                    captures: ctx.captures,
                }
            }
            Err(err) => {
                let err_msg = err.to_string();
                let artifacts_dir = self.save_artifacts(
                    &scenario.name,
                    ctx.driver,
                    &events.borrow(),
                    &ctx.steps,
                    &err_msg,
                );
                ScenarioResult {
                    name: scenario.name.clone(),
                    status: ScenarioStatus::Failed(err_msg),
                    duration,
                    steps: ctx.steps,
                    artifacts_dir: Some(artifacts_dir),
                    captures: ctx.captures,
                }
            }
        }
    }

    /// Writes the end-of-run viewport and widget tree next to the named
    /// captures of a passing scenario.
    fn save_capture_context(
        &self,
        name: &str,
        driver: &mut Driver<MockBackend, MockLoopHandler>,
    ) -> PathBuf {
        let dir = self.config.artifacts_root.join(name);
        let _ = std::fs::create_dir_all(&dir);
        if let Ok(img) = driver.screenshot(CaptureTarget::Viewport) {
            let _ = img.save_png(dir.join("screenshot.png"));
        }
        let _ = std::fs::write(dir.join("widget_tree.txt"), dump_widget_tree(driver.ui()));
        dir
    }

    fn save_artifacts(
        &self,
        name: &str,
        driver: &mut Driver<MockBackend, MockLoopHandler>,
        events: &[UiEvent],
        steps: &[String],
        err_msg: &str,
    ) -> PathBuf {
        let dir = self.config.artifacts_root.join(name);
        let _ = std::fs::create_dir_all(&dir);

        // 1. Screenshot of viewport or active window. Named captures taken
        //    earlier in the run are already under `screenshots/`.
        if let Ok(img) = driver.screenshot(CaptureTarget::Viewport) {
            let _ = img.save_png(dir.join("screenshot.png"));
        }

        // 2. Widget tree hierarchy dump
        let tree_dump = dump_widget_tree(driver.ui());
        let _ = std::fs::write(dir.join("widget_tree.txt"), tree_dump);

        // 3. Chronological events log
        let mut events_dump = String::new();
        for (i, ev) in events.iter().enumerate() {
            events_dump.push_str(&format!("[{i:03}] {ev:?}\n"));
        }
        let _ = std::fs::write(dir.join("events.log"), events_dump);

        // 4. Error and execution steps
        let mut err_dump = format!("Error: {err_msg}\n\nSteps executed ({}):\n", steps.len());
        for (i, step) in steps.iter().enumerate() {
            err_dump.push_str(&format!("{}. {step}\n", i + 1));
        }
        let _ = std::fs::write(dir.join("error.txt"), err_dump);

        dir
    }
}

/// Removes the files a previous run of the same scenario left behind, so a
/// passing rerun does not keep a stale `error.txt` or capture.
fn clear_stale_artifacts(dir: &Path) {
    let _ = std::fs::remove_dir_all(dir.join(NAMED_CAPTURES_DIR));
    for file in [
        "screenshot.png",
        "widget_tree.txt",
        "events.log",
        "error.txt",
    ] {
        let _ = std::fs::remove_file(dir.join(file));
    }
}

/// Dumps a formatted text visualization of the UI widget hierarchy.
pub fn dump_widget_tree<B: Backend>(ui: &Ui<B>) -> String {
    let mut out = String::new();
    let specs: Vec<WidgetSpec> = ui.e2e_widget_specs().cloned().collect();

    // Find root widgets (widgets without parents, or Window kinds)
    let roots: Vec<&WidgetSpec> = specs
        .iter()
        .filter(|s| s.parent.is_none() || s.kind == WidgetKind::Window)
        .collect();

    let mut visited = HashSet::new();

    for root in roots {
        format_widget_node(ui, root, 0, &mut out, &mut visited);
    }

    // Check for any orphaned widgets not reached through roots
    let orphans: Vec<&WidgetSpec> = specs.iter().filter(|s| !visited.contains(&s.id)).collect();
    if !orphans.is_empty() {
        out.push_str("\n[Orphaned / Unattached Widgets]:\n");
        for orphan in orphans {
            format_widget_node(ui, orphan, 1, &mut out, &mut visited);
        }
    }

    out
}

fn format_widget_node<B: Backend>(
    ui: &Ui<B>,
    spec: &WidgetSpec,
    depth: usize,
    out: &mut String,
    visited: &mut HashSet<WidgetId>,
) {
    visited.insert(spec.id);
    let indent = "  ".repeat(depth);

    let text_part = spec
        .text
        .as_deref()
        .map(|t| format!(" \"{t}\""))
        .unwrap_or_default();
    let size_part = spec
        .size
        .map(|(w, h)| format!(" ({w}x{h})"))
        .unwrap_or_default();
    let pos_part = spec
        .position
        .map(|(x, y)| format!(" at {x},{y}"))
        .unwrap_or_default();

    let enabled_str = if spec.enabled.unwrap_or(true) {
        "enabled"
    } else {
        "disabled"
    };

    out.push_str(&format!(
        "{indent}{:?} #{}{text_part}{size_part}{pos_part} [{enabled_str}]\n",
        spec.kind, spec.id.0
    ));

    // Find children
    let children: Vec<WidgetSpec> = ui
        .e2e_widget_specs()
        .filter(|s| s.parent == Some(spec.id) && !visited.contains(&s.id))
        .cloned()
        .collect();

    for child in &children {
        format_widget_node(ui, child, depth + 1, out, visited);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::e2e::CaptureImage;
    #[cfg(feature = "widgets-pickers")]
    use native_gui_core::{ColorDialogData, Rgba};

    fn temp_root(tag: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!(
            "native-gui-harness-captures-{tag}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        root
    }

    fn registry(root: &Path) -> ScenarioRegistry {
        ScenarioRegistry::new().with_config(HarnessConfig {
            backend: BackendType::Mock,
            default_timeout: Duration::from_secs(30),
            step_timeout: Duration::from_secs(2),
            artifacts_root: root.to_path_buf(),
        })
    }

    fn open_main_window(ctx: &mut ScenarioContext) -> GuiResult<WidgetId> {
        let window = ctx
            .driver
            .ui_mut()
            .create(WidgetKind::Window, Some("Main"))?;
        let button = ctx
            .driver
            .ui_mut()
            .create(WidgetKind::Button, Some("Pick color"))?;
        ctx.driver.ui_mut().attach(window, button)?;
        ctx.driver.ui_mut().show(window)?;
        ctx.driver.ui_mut().show(button)?;
        Ok(window)
    }

    #[test]
    fn named_capture_is_written_on_success() {
        let root = temp_root("success");
        let mut registry = registry(&root);
        registry.register_fn("capture_success", |ctx| {
            let window = open_main_window(ctx)?;
            ctx.capture_window("main_window", window)?;
            ctx.capture_viewport("viewport")?;
            Ok(())
        });
        let report = registry.run_all();
        let result = &report.results[0];
        assert!(result.is_pass(), "{:?}", result.status);
        let dir = root.join("capture_success");
        assert_eq!(result.artifacts_dir.as_deref(), Some(dir.as_path()));
        let names: Vec<&str> = result.captures.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, ["main_window", "viewport"]);
        for capture in &result.captures {
            assert_eq!(
                capture.path,
                dir.join(NAMED_CAPTURES_DIR)
                    .join(format!("{}.png", capture.name))
            );
            let image = CaptureImage::load_png(&capture.path).expect("named capture decodes");
            assert_eq!(
                (image.width(), image.height()),
                (capture.width, capture.height)
            );
        }
        assert!(result.steps.iter().any(|s| s == "capture: main_window"));
        assert!(dir.join("screenshot.png").is_file());
        assert!(dir.join("widget_tree.txt").is_file());
        assert!(!dir.join("error.txt").exists());
        assert!(report
            .to_json()
            .contains("\"named_screenshots\": [\"main_window\", \"viewport\"]"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn passing_scenario_without_captures_writes_nothing() {
        let root = temp_root("quiet");
        let mut registry = registry(&root);
        registry.register_fn("no_captures", |ctx| open_main_window(ctx).map(|_| ()));
        let report = registry.run_all();
        assert!(report.results[0].is_pass());
        assert!(report.results[0].artifacts_dir.is_none());
        assert!(!root.join("no_captures").exists());
    }

    #[test]
    fn capture_names_with_path_syntax_are_refused() {
        let root = temp_root("names");
        let mut registry = registry(&root);
        registry.register_fn("capture_names", |ctx| {
            open_main_window(ctx)?;
            for bad in [
                "",
                "../escape",
                "a/b",
                "a\\b",
                "..",
                ".hidden",
                "shot.png",
                "x y",
            ] {
                let err = ctx
                    .capture_viewport(bad)
                    .expect_err("invalid capture name must be refused");
                assert!(err.to_string().contains("e2e.capture"), "{err}");
            }
            assert!(validate_capture_name(&"x".repeat(97)).is_err());
            assert!(validate_capture_name("save_dialog-2").is_ok());
            assert!(ctx.captures().is_empty());
            Ok(())
        });
        let report = registry.run_all();
        assert!(
            report.results[0].is_pass(),
            "{:?}",
            report.results[0].status
        );
        assert!(!root.join("escape.png").exists());
        assert!(!root.join("capture_names").join("escape.png").exists());
        assert!(!root.join("capture_names").join(NAMED_CAPTURES_DIR).exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    #[cfg(feature = "widgets-pickers")]
    fn dialog_capture_is_distinct_from_the_viewport() {
        let root = temp_root("dialog");
        let mut registry = registry(&root);
        registry.register_fn("capture_dialog", |ctx| {
            open_main_window(ctx)?;
            let picker = ctx
                .driver
                .ui_mut()
                .create(WidgetKind::ColorDialog, Some("Highlight color"))?;
            ctx.driver.ui_mut().set_color_dialog_data(
                picker,
                ColorDialogData::new(Rgba::new(10, 120, 200, 255)),
            )?;
            ctx.step("click Pick color, then the color dialog appears");
            ctx.driver.ui_mut().show(picker)?;
            let dialog = ctx
                .driver
                .expect_dialog(&Locator::kind(WidgetKind::ColorDialog))?;
            ctx.capture_dialog("color_dialog", &dialog)?;
            ctx.capture_viewport("viewport")?;

            let token = ctx
                .driver
                .ui_mut()
                .show_confirm_dialog("Discard changes?", "Unsaved edits will be lost.")?;
            let prompt = ctx
                .driver
                .dialogs()?
                .into_iter()
                .find(|d| d.token() == Some(token))
                .expect("pending confirm prompt is listed");
            ctx.capture_dialog("discard_prompt", &prompt)?;
            assert!(ctx.capture_prompt("missing_prompt", token + 100).is_err());
            Ok(())
        });
        let report = registry.run_all();
        let result = &report.results[0];
        assert!(result.is_pass(), "{:?}", result.status);
        let load = |name: &str| {
            CaptureImage::load_png(
                root.join("capture_dialog")
                    .join(NAMED_CAPTURES_DIR)
                    .join(format!("{name}.png")),
            )
            .expect("capture decodes")
        };
        let dialog = load("color_dialog");
        let viewport = load("viewport");
        let prompt = load("discard_prompt");
        assert_eq!((dialog.width(), dialog.height()), (420, 240));
        assert!(viewport.width() >= 800 && viewport.height() >= 600);
        assert_ne!(dialog, viewport);
        assert_eq!((prompt.width(), prompt.height()), (420, 240));
        assert_ne!(prompt, dialog);
        assert!(!root
            .join("capture_dialog")
            .join(NAMED_CAPTURES_DIR)
            .join("missing_prompt.png")
            .exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn failure_keeps_earlier_named_captures() {
        let root = temp_root("failure");
        let mut registry = registry(&root);
        registry.register_fn("capture_then_fail", |ctx| {
            open_main_window(ctx)?;
            ctx.capture_viewport("before_failure")?;
            Err(GuiError::Backend("expected failure".to_owned()))
        });
        let report = registry.run_all();
        let result = &report.results[0];
        assert!(result.is_failure());
        let dir = root.join("capture_then_fail");
        assert_eq!(result.captures.len(), 1);
        assert!(dir
            .join(NAMED_CAPTURES_DIR)
            .join("before_failure.png")
            .is_file());
        assert!(dir.join("screenshot.png").is_file());
        assert!(dir.join("error.txt").is_file());
        let error = std::fs::read_to_string(dir.join("error.txt")).unwrap();
        assert!(error.contains("capture: before_failure"), "{error}");

        // A passing rerun of the same scenario clears the stale failure bundle.
        let mut rerun = registry_for_rerun(&root);
        rerun.register_fn("capture_then_fail", |ctx| open_main_window(ctx).map(|_| ()));
        assert!(rerun.run_all().results[0].is_pass());
        assert!(!dir.join("error.txt").exists());
        assert!(!dir.join(NAMED_CAPTURES_DIR).exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    fn registry_for_rerun(root: &Path) -> ScenarioRegistry {
        registry(root)
    }
}
