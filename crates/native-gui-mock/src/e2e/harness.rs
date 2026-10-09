//! E2E test harness, backend selection, scenario runner, and failure artifacts.
//!
//! Runs registered scenarios on Mock. Native backends use `Driver` directly.
//! On failure, captures and saves
//! screenshots, the UI widget tree hierarchy, chronological event logs, and error
//! reports into `target/native-gui-e2e/[scenario_name]/`.

use std::cell::RefCell;
use std::collections::HashSet;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

use crate::e2e::{CaptureTarget, Driver};
use crate::MockBackend;
use native_gui_core::error::GuiResult;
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
    /// Path to failure artifacts directory, if saved.
    pub artifacts_dir: Option<PathBuf>,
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
            "  <testsuite name=\"nrg-e2e\" tests=\"{}\" failures=\"{}\" skipped=\"{}\" time=\"{:.3}\">\n",
            self.total(),
            self.failed(),
            self.skipped(),
            total_secs
        ));

        for res in &self.results {
            let dur_secs = res.duration.as_secs_f64();
            xml.push_str(&format!(
                "    <testcase name=\"{}\" classname=\"nrg.e2e\" time=\"{:.3}\"",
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
            };
        }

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
            };
        }

        match result {
            Ok(()) => ScenarioResult {
                name: scenario.name.clone(),
                status: ScenarioStatus::Passed,
                duration,
                steps: ctx.steps,
                artifacts_dir: None,
            },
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
                }
            }
        }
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

        // 1. Screenshot of viewport or active window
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

    #[test]
    fn backend_type_from_env_rejects_legacy_nrg_variable() {
        // B-1081: Legacy NRG_E2E_BACKEND is ignored without fallback.
        std::env::remove_var("NATIVE_GUI_E2E_BACKEND");
        std::env::set_var("NRG_E2E_BACKEND", "win32");
        assert_eq!(BackendType::from_env(), BackendType::platform_default());
        std::env::remove_var("NRG_E2E_BACKEND");

        std::env::set_var("NATIVE_GUI_E2E_BACKEND", "win32");
        assert_eq!(BackendType::from_env(), BackendType::Win32);
        std::env::remove_var("NATIVE_GUI_E2E_BACKEND");
    }
}
