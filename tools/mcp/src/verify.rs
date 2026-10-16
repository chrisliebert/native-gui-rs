//! Verification routing and execution tools (MCP-003, backlog B-283).
//!
//! This module turns the `test-matrix` skill's lane rules into data and adds a
//! bounded exec tier so agents can ask *what must run* and *run it* without
//! re-deriving either from prose:
//!
//! - [`verification_plan`] — pure: maps changed paths to the lanes that apply,
//!   with the exact command, exit criteria, and whether the lane can run on
//!   this host at all.
//! - [`run_lane`] — exec: runs one allowlisted lane with a pinned working
//!   directory (the repository root), a timeout with kill, capped output, and
//!   a compact structured result (status, failing tests, first error block).
//! - [`gallery_verify`] — the `gallery_verify` lane as its own convenience
//!   tool.
//! - [`example_run`] — exec: runs a `mock_*` walkthrough headlessly and parses
//!   its PASS/FAIL summary. `gui_*` names are refused: this tier never
//!   launches interactive windows unattended.
//! - [`e2e_run`] — exec: runs the opt-in `e2e` library or reference suite with
//!   an optional scenario filter and a `NATIVE_GUI_E2E_BACKEND` override.
//! - [`e2e_screenshot`] / [`e2e_tree`] / [`e2e_artifacts`] — exec: inspect a
//!   scenario's failure artifact bundle (running it first when absent) under
//!   the harness artifacts root, honouring `NATIVE_GUI_E2E_ARTIFACTS_DIR`.
//! - [`e2e_scenarios`] — pure: registered scenario names from a static scan of
//!   the library and reference suite sources.
//!
//! # Safety model (research doc section 5)
//!
//! Commands come from the static tables below — never from tool input. Caller
//! input can only *select* a lane (and, for `example_run`, a `mock_*` example
//! name plus simple example arguments validated against a character
//! allowlist). Every run pins `current_dir` to the repository root, writes
//! its full log under `target/mcp-exec/`, and returns a capped summary; the
//! uncapped log stays on disk for humans. Lanes that need another platform
//! (GTK on Linux, the Win32 test suite on Windows) report `available: false`
//! instead of failing at spawn time, and the plan says why.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use crate::{optional_str, to_text, ToolError, ToolResult, E2E_REFERENCE_SOURCE, EXAMPLES_DIR};

/// Hard cap on a caller-supplied timeout.
pub const MAX_TIMEOUT_SECS: u64 = 1800;
/// Default number of log lines returned in `tail`.
pub const DEFAULT_TAIL_LINES: usize = 60;
/// Maximum number of log lines a caller may request in `tail`.
pub const MAX_TAIL_LINES: usize = 400;
/// Cap on how much of a lane log is read back for summarization.
const MAX_LOG_READ_BYTES: u64 = 4 * 1024 * 1024;
/// Where full lane logs are written (relative to the repository root).
pub const LOG_DIR: &str = "target/mcp-exec";

// ---------------------------------------------------------------------------
// Lane table (the skill's rules as data)
// ---------------------------------------------------------------------------

/// A host platform a lane needs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    Windows,
    Linux,
    // No macOS-only lane exists yet: the Cocoa lane cross-checks from any
    // host (the `macos-verify` skill), and macOS CI cells are CI wiring rather
    // than a local command. The variant stays so a future lane can declare it.
    #[allow(dead_code)]
    MacOs,
}

impl Platform {
    fn label(self) -> &'static str {
        match self {
            Platform::Windows => "windows",
            Platform::Linux => "linux",
            Platform::MacOs => "macos",
        }
    }

    fn is_host(self) -> bool {
        match self {
            Platform::Windows => cfg!(target_os = "windows"),
            Platform::Linux => cfg!(target_os = "linux"),
            Platform::MacOs => cfg!(target_os = "macos"),
        }
    }
}

/// One allowlisted verification lane.
#[derive(Debug)]
pub struct LaneSpec {
    /// Stable lane id, used by [`run_lane`] and referenced by the plan.
    pub id: &'static str,
    /// What the lane proves.
    pub description: &'static str,
    /// Command program (allowlisted by construction).
    pub program: &'static str,
    /// Command arguments (allowlisted by construction).
    pub args: &'static [&'static str],
    /// Host platforms the lane can run on; empty means any host.
    pub platforms: &'static [Platform],
    /// Default timeout, and the value used when the caller omits one.
    pub default_timeout_secs: u64,
    /// What a passing run means.
    pub exit_criteria: &'static str,
}

static STATIC_LANES: &[LaneSpec] = &[
    LaneSpec {
        id: "mock_tests",
        description: "Headless Mock suite (L1-L2) plus integration tests and doctests.",
        program: "cargo",
        args: &["test", "-p", "native-gui-core", "-p", "native-gui-mock", "-p", "native-gui", "-p", "native-gui-examples"],
        platforms: &[],
        default_timeout_secs: 1200,
        exit_criteria: "exit 0; every suite reports 0 failed",
    },
    LaneSpec {
        id: "nextest_ci",
        description: "The CI profile of the Mock suite (requires cargo-nextest).",
        program: "cargo",
        args: &["nextest", "run", "-p", "native-gui-core", "-p", "native-gui-mock", "-p", "native-gui", "-p", "native-gui-examples", "--profile", "ci"],
        platforms: &[],
        default_timeout_secs: 1200,
        exit_criteria: "exit 0; nextest reports no failing tests",
    },
    LaneSpec {
        id: "check_examples",
        description: "Type-check every example with default features.",
        program: "cargo",
        args: &["check", "-p", "native-gui-examples", "--examples"],
        platforms: &[],
        default_timeout_secs: 900,
        exit_criteria: "exit 0 (no warnings expected)",
    },
    LaneSpec {
        id: "lib_tests_win32",
        description: "Win32 backend unit and runtime tests.",
        program: "cargo",
        args: &["test", "-p", "native-gui-win32", "-p", "native-gui", "--features", "native-gui/windows-backend", "--lib"],
        platforms: &[Platform::Windows],
        default_timeout_secs: 1800,
        exit_criteria: "exit 0; runtime tests need a real desktop session",
    },
    LaneSpec {
        id: "check_examples_win32",
        description: "Type-check every example against the Win32 backend.",
        program: "cargo",
        args: &["check", "-p", "native-gui-examples", "--examples", "--features", "windows-backend"],
        platforms: &[Platform::Windows],
        default_timeout_secs: 900,
        exit_criteria: "exit 0",
    },
    LaneSpec {
        id: "check_tests_win32",
        description: "Cross-target type-check of the Win32 *test* surface (B-833); runs off-Windows so a `tests/` target that only compiles on stable Windows is caught before a native runner.",
        program: "cargo",
        args: [
            "check",
            "-p",
            "native-gui-core",
            "-p",
            "native-gui-mock",
            "-p",
            "native-gui-win32",
            "-p",
            "native-gui",
            "-p",
            "native-gui-examples",
            "--target",
            "x86_64-pc-windows-msvc",
            "--features",
            "native-gui/windows-backend,native-gui-examples/windows-backend",
            "--tests",
        ]
        .as_slice(),
        platforms: &[],
        default_timeout_secs: 900,
        exit_criteria: "exit 0; needs the x86_64-pc-windows-msvc target installed",
    },
    LaneSpec {
        id: "e2e_lib_tests",
        description: "Library suite with the opt-in `e2e` feature (driver, harness, dialogs, and visual assertions).",
        program: "cargo",
        args: &["test", "-p", "native-gui-mock", "--features", "e2e", "--lib"],
        platforms: &[],
        default_timeout_secs: 1800,
        exit_criteria: "exit 0; every suite reports 0 failed",
    },
    LaneSpec {
        id: "e2e_reference_suites",
        description: "Reference E2E scenarios (notepad, todo board, dialog flows) under the opt-in `e2e` feature.",
        program: "cargo",
        args: &["test", "-p", "native-gui-examples", "--features", "e2e", "--test", "e2e_reference_suites"],
        platforms: &[],
        default_timeout_secs: 900,
        exit_criteria: "exit 0; every scenario passes or is explicitly skipped",
    },
    LaneSpec {
        id: "e2e_examples_check",
        description: "Type-check every example with the opt-in `e2e` feature enabled.",
        program: "cargo",
        args: &["check", "-p", "native-gui-examples", "--examples", "--features", "e2e"],
        platforms: &[],
        default_timeout_secs: 900,
        exit_criteria: "exit 0",
    },
    LaneSpec {
        id: "gtk_lib_check",
        description: "Check the GTK4 backend library (Linux lane).",
        program: "cargo",
        args: &["check", "-p", "native-gui-gtk", "-p", "native-gui", "--features", "native-gui/gtk-backend", "--lib"],
        platforms: &[Platform::Linux],
        default_timeout_secs: 900,
        exit_criteria: "exit 0; needs GTK4 development libraries",
    },
    LaneSpec {
        id: "gtk_examples_check",
        description: "Type-check every example against the GTK4 backend (Linux lane).",
        program: "cargo",
        args: &["check", "-p", "native-gui-examples", "--examples", "--features", "gtk-backend"],
        platforms: &[Platform::Linux],
        default_timeout_secs: 900,
        exit_criteria: "exit 0; needs GTK4 development libraries",
    },
    LaneSpec {
        id: "gtk_e2e_contract",
        description: "GTK4 E2E native-action contract fixture, run in its own process under Xvfb (Linux lane).",
        program: "xvfb-run",
        args: &[
            "-a",
            "cargo",
            "test",
            "-p",
            "native-gui",
            "--features",
            "gtk-backend,e2e",
            "--test",
            "gtk_contracts",
            "--",
            "--nocapture",
        ],
        platforms: &[Platform::Linux],
        default_timeout_secs: 1800,
        exit_criteria: "exit 0; needs GTK4 development libraries and xvfb-run",
    },
    LaneSpec {
        id: "cocoa_cross_check",
        description: "Cross-check the Cocoa backend from any host.",
        program: "cargo",
        args: [
            "check",
            "-p",
            "native-gui-cocoa",
            "-p",
            "native-gui",
            "--target",
            "aarch64-apple-darwin",
            "--lib",
            "--features",
            "native-gui/cocoa-backend",
        ]
        .as_slice(),
        platforms: &[],
        default_timeout_secs: 1200,
        exit_criteria: "exit 0; needs the aarch64-apple-darwin target installed",
    },
    LaneSpec {
        id: "clippy",
        description: "Clippy over all targets with warnings denied (default features).",
        program: "cargo",
        args: &["clippy", "-p", "native-gui-core", "-p", "native-gui-mock", "-p", "native-gui", "-p", "native-gui-examples", "--all-targets", "--", "-D", "warnings"],
        platforms: &[],
        default_timeout_secs: 1200,
        exit_criteria: "exit 0",
    },
    LaneSpec {
        id: "fmt_check",
        description: "rustfmt drift check for the whole workspace.",
        program: "cargo",
        args: &["fmt", "--check"],
        platforms: &[],
        default_timeout_secs: 300,
        exit_criteria: "exit 0",
    },
    LaneSpec {
        id: "mcp_tests",
        description: "Unit, protocol, and concurrency tests of this MCP server.",
        program: "cargo",
        args: &["test", "-p", "native-gui-mcp"],
        platforms: &[],
        default_timeout_secs: 900,
        exit_criteria: "exit 0",
    },
    LaneSpec {
        id: "mcp_stdio_smoke",
        description: "Protocol-level stdio smoke test: spawns the server and drives initialize/tools/list/tools/call plus the backlog write path.",
        program: "python",
        args: &["scripts/mcp_stdio_smoke.py"],
        platforms: &[],
        default_timeout_secs: 600,
        exit_criteria: "exit 0; every scripted MCP check passes (rebuilds the server, so a resident editor server may hold target/debug)",
    },
    LaneSpec {
        id: "book_check",
        description: "Book hygiene: SUMMARY parity, skeletons, links, outline references.",
        program: "python",
        args: &["scripts/check_book.py"],
        platforms: &[],
        default_timeout_secs: 300,
        exit_criteria: "exit 0; 0 issues",
    },
    LaneSpec {
        id: "book_samples_check",
        description: "Compile the book's fenced Rust samples.",
        program: "python",
        args: &["scripts/check_book_samples.py", "--compile"],
        platforms: &[],
        default_timeout_secs: 900,
        exit_criteria: "exit 0",
    },
    LaneSpec {
        id: "backlog_check",
        description: "Backlog table hygiene (cell count, ids, vocabulary, claims).",
        program: "python",
        args: &["scripts/check_backlog.py"],
        platforms: &[],
        default_timeout_secs: 300,
        exit_criteria: "exit 0; 0 issues (warnings allowed)",
    },
    LaneSpec {
        id: "example_coverage",
        description: "gui_*/mock_* twin coverage and runner-script wiring.",
        program: "python",
        args: &["scripts/check_example_coverage.py"],
        platforms: &[],
        default_timeout_secs: 300,
        exit_criteria: "exit 0",
    },
    LaneSpec {
        id: "dx_metrics",
        description: "DX-008 acceptance metrics (starter template, tutorial budget, surfaces).",
        program: "python",
        args: &["scripts/check_dx_metrics.py", "--run"],
        platforms: &[],
        default_timeout_secs: 900,
        exit_criteria: "exit 0",
    },
    LaneSpec {
        id: "hygiene_all",
        description: "Every fast documentation and customization checker, through scripts/check_all.py.",
        program: "python",
        args: &["scripts/check_all.py"],
        platforms: &[],
        default_timeout_secs: 1800,
        exit_criteria: "exit 0; every selected checker passes",
    },
    LaneSpec {
        id: "gallery_verify",
        description: "Screenshot manifest and generated-gallery integrity.",
        program: "python",
        args: &["scripts/update_screenshot_gallery.py", "--verify"],
        platforms: &[],
        default_timeout_secs: 300,
        exit_criteria: "exit 0; every captured screenshot exists and is valid",
    },
];

/// Every static lane id, in table order.
pub fn lane_ids() -> Vec<&'static str> {
    STATIC_LANES.iter().map(|lane| lane.id).collect()
}

fn static_lane(id: &str) -> Option<&'static LaneSpec> {
    STATIC_LANES.iter().find(|lane| lane.id == id)
}

/// A lane resolved to a runnable command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedLane {
    /// Lane id as accepted by [`run_lane`].
    pub id: String,
    /// Program to run.
    pub program: String,
    /// Arguments to pass (never parsed by a shell).
    pub args: Vec<String>,
    /// Timeout applied when the caller does not override it.
    pub default_timeout_secs: u64,
    /// What a passing run means.
    pub exit_criteria: String,
}

impl ResolvedLane {
    /// The command as a copy-pasteable line.
    pub fn command_line(&self) -> String {
        let mut parts = vec![self.program.clone()];
        parts.extend(self.args.iter().cloned());
        parts.join(" ")
    }
}

/// Example names accepted by [`example_run`]: `mock_*`, lowercase words.
fn is_valid_example_name(name: &str) -> bool {
    name.strip_prefix("mock_").is_some_and(|rest| {
        !rest.is_empty()
            && rest
                .chars()
                .all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '_')
    })
}

/// Example arguments: short, shell-free tokens only (cargo receives them after
/// `--`, so they can never be mistaken for cargo flags).
fn validate_example_args(args: &[String]) -> Result<(), ToolError> {
    if args.len() > 16 {
        return Err(ToolError::InvalidArguments(
            "example_run accepts at most 16 arguments".to_owned(),
        ));
    }
    for arg in args {
        if arg.is_empty() || arg.len() > 200 {
            return Err(ToolError::InvalidArguments(
                "example_run arguments must be 1..=200 characters".to_owned(),
            ));
        }
        let ok = arg.chars().all(|ch| {
            ch.is_ascii_alphanumeric() || matches!(ch, '_' | '-' | '/' | '.' | ':' | '=')
        });
        if !ok {
            return Err(ToolError::InvalidArguments(format!(
                "example_run argument {arg:?} contains characters outside [A-Za-z0-9_-./:=]"
            )));
        }
    }
    Ok(())
}

/// Resolves a lane id to its command.
///
/// Static lanes come from [`STATIC_LANES`]; two dynamic families are accepted
/// and validated against the repository:
///
/// - `example_run:<mock_name>` — the example file must exist.
/// - `script_test:<checker>` — `scripts/<checker>_test.py` must exist.
pub fn resolve_lane(repo_root: &Path, id: &str) -> Result<ResolvedLane, ToolError> {
    if let Some(spec) = static_lane(id) {
        return Ok(ResolvedLane {
            id: spec.id.to_owned(),
            program: spec.program.to_owned(),
            args: spec.args.iter().map(|arg| (*arg).to_owned()).collect(),
            default_timeout_secs: spec.default_timeout_secs,
            exit_criteria: spec.exit_criteria.to_owned(),
        });
    }

    if let Some(example) = id.strip_prefix("example_run:") {
        if !is_valid_example_name(example) {
            return Err(ToolError::InvalidArguments(format!(
                "example_run lane ids take a mock_* example name, got {id}"
            )));
        }
        let file = repo_root.join(EXAMPLES_DIR).join(format!("{example}.rs"));
        if !file.is_file() {
            return Err(ToolError::InvalidArguments(format!(
                "no example file at {}",
                file.display()
            )));
        }
        return Ok(ResolvedLane {
            id: id.to_owned(),
            program: "cargo".to_owned(),
            args: vec![
                "run".to_owned(),
                "-p".to_owned(),
                "native-gui-examples".to_owned(),
                "--example".to_owned(),
                example.to_owned(),
            ],
            default_timeout_secs: 600,
            exit_criteria: "exit 0; the walkthrough prints PASS and no [fail] line".to_owned(),
        });
    }

    if let Some(script) = id.strip_prefix("script_test:") {
        let valid = !script.is_empty()
            && script
                .chars()
                .all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '_');
        if !valid {
            return Err(ToolError::InvalidArguments(format!(
                "script_test lane ids take a checker name, got {id}"
            )));
        }
        let test_file = repo_root.join("scripts").join(format!("{script}_test.py"));
        if !test_file.is_file() {
            return Err(ToolError::InvalidArguments(format!(
                "no test file at {}",
                test_file.display()
            )));
        }
        return Ok(ResolvedLane {
            id: id.to_owned(),
            program: "python".to_owned(),
            args: vec![format!("scripts/{script}_test.py")],
            default_timeout_secs: 300,
            exit_criteria: "exit 0".to_owned(),
        });
    }

    Err(ToolError::InvalidArguments(format!(
        "unknown lane {id:?}; call verification_plan for the applicable lanes"
    )))
}

/// Whether a static lane can run on this host, with the reason when it cannot.
fn availability(repo_root: &Path, lane: &LaneSpec) -> (bool, Option<String>) {
    if let Some(needed) = lane.platforms.iter().find(|platform| !platform.is_host()) {
        return (
            false,
            Some(format!(
                "needs the {} host (host is {})",
                needed.label(),
                host_label()
            )),
        );
    }
    if lane.program == "python" {
        let script = lane.args.first().copied().unwrap_or_default();
        if !repo_root.join(script).is_file() {
            return (false, Some(format!("missing {script}")));
        }
    }
    (true, None)
}

fn host_label() -> &'static str {
    if cfg!(target_os = "windows") {
        "windows"
    } else if cfg!(target_os = "linux") {
        "linux"
    } else if cfg!(target_os = "macos") {
        "macos"
    } else {
        "other"
    }
}

// ---------------------------------------------------------------------------
// Path rules (which lanes a change set needs)
// ---------------------------------------------------------------------------

/// A change-class rule: any path with one of `prefixes` and one of `suffixes`
/// (empty lists match everything) needs `lanes`.
struct PathRule {
    prefixes: &'static [&'static str],
    suffixes: &'static [&'static str],
    lanes: &'static [&'static str],
    reason: &'static str,
}

/// The rules, applied in order; every match contributes its lanes.
///
/// Mirrors `.github/skills/test-matrix/SKILL.md` and `docs/quality/testing-matrix.md`:
/// Mock first, then the native lanes the path actually touches, then the
/// repository-hygiene checkers for docs, screenshots, and tooling.
static PATH_RULES: &[PathRule] = &[
    PathRule {
        prefixes: &["crates/native-gui-win32/"],
        suffixes: &[],
        lanes: &["lib_tests_win32", "check_examples_win32"],
        reason: "Win32 backend changes need the Windows runtime suite and example checks",
    },
    PathRule {
        prefixes: &["crates/native-gui-gtk/"],
        suffixes: &[],
        lanes: &["gtk_lib_check", "gtk_examples_check", "gtk_e2e_contract"],
        reason: "GTK backend changes need the Linux GTK lib, example checks and native E2E contract",
    },
    PathRule {
        prefixes: &["crates/native-gui-cocoa/"],
        suffixes: &[],
        lanes: &["cocoa_cross_check"],
        reason: "Cocoa backend changes need the macOS cross-target check",
    },
    PathRule {
        prefixes: &["crates/native-gui-mock/"],
        suffixes: &[],
        lanes: &["mock_tests", "check_examples"],
        reason: "Mock backend changes need the headless suite and example checks",
    },
    PathRule {
        prefixes: &["crates/native-gui-mock/src/e2e.rs", "crates/native-gui-mock/src/e2e/"],
        suffixes: &[],
        lanes: &["e2e_lib_tests", "e2e_examples_check"],
        reason: "E2E driver changes need the opt-in e2e-feature library suite and its example check",
    },
    PathRule {
        prefixes: &["crates/native-gui-core/", "crates/native-gui/", "crates/native-gui-mock/", "crates/native-gui-gtk/", "crates/native-gui-win32/", "crates/native-gui-cocoa/"],
        suffixes: &[],
        lanes: &["mock_tests", "check_examples", "clippy"],
        reason: "library source changes need the Mock suite, example checks, and clippy",
    },
    PathRule {
        prefixes: &["apps/native-gui-examples/examples/gui_"],
        suffixes: &[".rs"],
        lanes: &["check_examples", "example_coverage"],
        reason: "native example changes need default-feature example checks and coverage wiring",
    },
    PathRule {
        prefixes: &["apps/native-gui-examples/examples/mock_"],
        suffixes: &[".rs"],
        lanes: &["mock_tests", "example_coverage"],
        reason: "mock walkthrough changes need the example's own tests and coverage wiring",
    },
    PathRule {
        prefixes: &[
            "apps/native-gui-examples/examples/common/text_editor_core.rs",
        ],
        suffixes: &[],
        lanes: &["e2e_lib_tests", "e2e_reference_suites"],
        reason: "shared core imported by apps/native-gui-examples/tests/e2e_reference_suites.rs, so the opt-in e2e lanes cover it too (B-847)",
    },
    PathRule {
        prefixes: &["apps/native-gui-examples/examples/common/"],
        suffixes: &[],
        lanes: &["mock_tests", "check_examples", "check_tests_win32"],
        reason: "shared example cores are covered by the Mock suite and example checks; cross-target Win32 test-surface check catches a target-gated unstable API pulled into a test target (B-833)",
    },
    PathRule {
        prefixes: &[
            E2E_REFERENCE_SOURCE,
        ],
        suffixes: &[],
        lanes: &["e2e_reference_suites"],
        reason: "the reference E2E suites run under the opt-in e2e feature",
    },
    PathRule {
        prefixes: &["crates/native-gui/tests/gtk_contracts.rs"],
        suffixes: &[],
        lanes: &["gtk_e2e_contract"],
        reason: "the GTK contract fixture drives the E2E native-action path under Xvfb",
    },
    PathRule {
        prefixes: &["crates/native-gui/tests/", "apps/native-gui-examples/tests/"],
        suffixes: &[],
        lanes: &["check_tests_win32"],
        reason: "test targets must type-check on the Win32 test surface, cross-target (B-833)",
    },
    PathRule {
        prefixes: &["apps/native-gui-examples/"],
        suffixes: &[],
        lanes: &["mock_tests", "check_examples", "clippy"],
        reason: "example package sources, tests and manifests need the Mock suite, example checks and clippy",
    },
    PathRule {
        prefixes: &["docs/backlog.md"],
        suffixes: &[],
        lanes: &["backlog_check"],
        reason: "backlog edits must keep the table well formed",
    },
    PathRule {
        prefixes: &["docs/screenshots/"],
        suffixes: &[],
        lanes: &["gallery_verify"],
        reason: "capture changes must keep the manifest and generated galleries honest",
    },
    PathRule {
        prefixes: &[
            "docs/quality/testing-matrix.md",
            "docs/reference/widget-reference.md",
        ],
        suffixes: &[],
        lanes: &["example_coverage"],
        reason: "widget-surface docs are checked against the example wiring",
    },
    PathRule {
        prefixes: &[".agents/skills/", ".github/skills/"],
        suffixes: &[],
        lanes: &["script_test:check_skill_parity"],
        reason: "the two skill trees must stay byte-identical (B-849)",
    },
    PathRule {
        prefixes: &["AGENTS.md", ".github/agents/", ".github/instructions/"],
        suffixes: &[],
        lanes: &["script_test:check_agent_customization"],
        reason: "custom-agent and instruction files must stay well formed (B-852)",
    },
    PathRule {
        prefixes: &["book/"],
        suffixes: &[],
        lanes: &["book_check"],
        reason: "book edits must keep SUMMARY, links, and the outline in sync",
    },
    PathRule {
        prefixes: &["tools/mcp/"],
        suffixes: &[],
        lanes: &["mcp_tests", "mcp_stdio_smoke"],
        reason: "MCP server changes need its unit suite and the protocol-level stdio smoke test",
    },
    PathRule {
        prefixes: &["Cargo.toml", "Cargo.lock", ".github/workflows/"],
        suffixes: &[],
        lanes: &["mock_tests", "check_examples", "clippy", "mcp_tests"],
        reason: "build and CI configuration changes affect every default lane",
    },
];

/// Normalizes a path for rule matching (forward slashes, no leading `./`).
fn normalize(path: &str) -> String {
    let trimmed = path.trim().trim_start_matches("./").replace('\\', "/");
    trimmed.trim_start_matches('/').to_owned()
}

/// The lanes a single path needs, with the reason each rule gave.
///
/// Returns `true` when at least one rule matched the path (even if the lanes
/// it names were already contributed by an earlier path in the same change
/// set), so a caller can distinguish "no rule" from "lanes already covered".
fn lanes_for_path(repo_root: &Path, path: &str, out: &mut Vec<(String, String)>) -> bool {
    let path = normalize(path);
    let mut matched = false;
    let mut push = |id: String, reason: &str| {
        if !out.iter().any(|(existing, _)| existing == &id) {
            out.push((id, reason.to_owned()));
        }
    };
    for rule in PATH_RULES {
        let prefix_ok = rule.prefixes.is_empty()
            || rule
                .prefixes
                .iter()
                .any(|prefix| path == *prefix || path.starts_with(prefix));
        let suffix_ok =
            rule.suffixes.is_empty() || rule.suffixes.iter().any(|suffix| path.ends_with(suffix));
        if prefix_ok && suffix_ok {
            matched = true;
            for lane in rule.lanes {
                push((*lane).to_owned(), rule.reason);
            }
        }
    }
    // Mock walkthroughs get their own runnable lane, and every changed script
    // gets its fixture-test lane when one exists.
    if let Some(name) = path
        .strip_prefix(EXAMPLES_DIR)
        .and_then(|rest| rest.strip_prefix("/mock_"))
        .and_then(|rest| rest.strip_suffix(".rs"))
    {
        let name = format!("mock_{name}");
        let lane = format!("example_run:{name}");
        if resolve_lane(repo_root, &lane).is_ok() {
            matched = true;
            push(
                lane,
                "run this walkthrough headlessly and read its PASS/FAIL summary",
            );
        }
    }
    if let Some(script) = path.strip_prefix("scripts/") {
        if let Some(name) = script.strip_suffix(".py") {
            let lane = format!("script_test:{name}");
            if resolve_lane(repo_root, &lane).is_ok() {
                matched = true;
                push(lane, "run this script's fixture tests");
            }
        }
    }
    matched
}

/// The pure lane-plan tool.
///
/// Arguments: `{ "changed_paths": ["crates/native-gui-core/src/ui.rs", ...] }` (required, 1..=200
/// entries).
pub fn verification_plan(repo_root: &Path, arguments: &Value) -> ToolResult {
    let paths = arguments
        .get("changed_paths")
        .and_then(Value::as_array)
        .ok_or_else(|| {
            ToolError::InvalidArguments("changed_paths must be an array of strings".to_owned())
        })?;
    if paths.is_empty() || paths.len() > 200 {
        return Err(ToolError::InvalidArguments(
            "changed_paths must hold 1..=200 paths".to_owned(),
        ));
    }

    let mut lanes: Vec<(String, String)> = Vec::new();
    let mut unknown: Vec<String> = Vec::new();
    let mut normalized_paths: Vec<String> = Vec::new();
    for entry in paths {
        let path = entry.as_str().ok_or_else(|| {
            ToolError::InvalidArguments("changed_paths entries must be strings".to_owned())
        })?;
        let normalized = normalize(path);
        let matched = lanes_for_path(repo_root, &normalized, &mut lanes);
        if !matched && !is_known_no_lane(&normalized) {
            unknown.push(normalized.clone());
        }
        normalized_paths.push(normalized);
    }

    let mut lane_payloads = Vec::new();
    for (id, reason) in &lanes {
        // Dynamic ids are validated by resolve_lane; static ids come from the table.
        let resolved = resolve_lane(repo_root, id);
        let (command, platforms, criteria, available, unavailable) = match &resolved {
            Ok(lane) => {
                let (available, unavailable) = static_lane(id)
                    .map(|spec| availability(repo_root, spec))
                    .unwrap_or_else(|| {
                        // Dynamic lanes are host-independent (cargo/python).
                        (true, None)
                    });
                let platforms = static_lane(id)
                    .map(|spec| {
                        if spec.platforms.is_empty() {
                            "any".to_owned()
                        } else {
                            spec.platforms
                                .iter()
                                .map(|platform| platform.label())
                                .collect::<Vec<_>>()
                                .join("+")
                        }
                    })
                    .unwrap_or_else(|| "any".to_owned());
                (
                    lane.command_line(),
                    platforms,
                    lane.exit_criteria.clone(),
                    available,
                    unavailable,
                )
            }
            Err(err) => (
                format!("<unresolved: {}>", err.message()),
                "any".to_owned(),
                String::new(),
                false,
                Some(err.message().to_owned()),
            ),
        };
        let description = static_lane(id)
            .map(|spec| spec.description)
            .unwrap_or("dynamic lane: one example or script fixture suite");
        lane_payloads.push(json!({
            "id": id,
            "reason": reason,
            "description": description,
            "command": command,
            "platforms": platforms,
            "available_on_this_host": available,
            "unavailable_reason": unavailable,
            "exit_criteria": criteria,
        }));
    }

    let runnable: Vec<&str> = lane_payloads
        .iter()
        .filter(|lane| lane["available_on_this_host"] == true)
        .filter_map(|lane| lane["id"].as_str())
        .collect();

    to_text(&json!({
        "host": host_label(),
        "repo_root": repo_root.display().to_string(),
        "changed_paths": normalized_paths,
        "lane_count": lane_payloads.len(),
        "runnable_on_this_host": runnable,
        "lanes": lane_payloads,
        "known_lanes": lane_ids(),
        "paths_without_lanes": unknown,
        "notes": plan_notes(&unknown),
    }))
}

/// Paths that legitimately need no lane (docs prose, changelog).
fn is_known_no_lane(path: &str) -> bool {
    const NO_LANE: &[&str] = &[
        "README.md",
        "CHANGELOG.md",
        "AGENTS.md",
        "CONTRIBUTING.md",
        "ADOPTERS.md",
        "LICENSE",
        "prd.md",
    ];
    NO_LANE.contains(&path)
        || path.starts_with("docs/")
        || path.starts_with("plan/")
        || path.ends_with(".md") && !path.starts_with("book/")
}

fn plan_notes(unknown: &[String]) -> Vec<String> {
    let mut notes = vec![
        "Lanes are the test-matrix skill's rules encoded as data; a lane's exact command and exit criteria travel with it.".to_owned(),
        "Runnable lanes can be executed with run_lane (or example_run for mock walkthroughs) with a pinned repo-root cwd, a timeout, and capped output.".to_owned(),
    ];
    if !unknown.is_empty() {
        notes.push(format!(
            "{} path(s) matched no rule; consult .github/skills/test-matrix/SKILL.md and run the default lanes (mock_tests, check_examples) when unsure.",
            unknown.len()
        ));
    }
    notes
}

// ---------------------------------------------------------------------------
// Exec substrate
// ---------------------------------------------------------------------------

/// How a run ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExecStatus {
    Passed,
    Failed,
    Timeout,
    SpawnError,
}

impl ExecStatus {
    fn label(self) -> &'static str {
        match self {
            ExecStatus::Passed => "passed",
            ExecStatus::Failed => "failed",
            ExecStatus::Timeout => "timeout",
            ExecStatus::SpawnError => "spawn_error",
        }
    }
}

/// Raw outcome of one process run.
#[derive(Debug)]
pub struct ProcessOutcome {
    pub status: ExecStatus,
    pub exit_code: Option<i32>,
    pub duration: Duration,
    pub log_path: PathBuf,
    pub log: String,
    pub spawn_error: Option<String>,
}

/// Runs one command with the repository root pinned as cwd.
///
/// stdout and stderr both stream into `target/mcp-exec/<lane>-<stamp>.log`, so
/// a long lane cannot deadlock on a full pipe and the uncapped evidence stays
/// on disk. The caller gets the (capped) log text back for summarization.
pub fn run_process(
    repo_root: &Path,
    program: &str,
    args: &[String],
    timeout: Duration,
    tag: &str,
) -> Result<ProcessOutcome, ToolError> {
    run_process_with_env(repo_root, program, args, &[], timeout, tag)
}

/// Runs one command with the repository root pinned as cwd and explicit environment variables.
pub fn run_process_with_env(
    repo_root: &Path,
    program: &str,
    args: &[String],
    envs: &[(&str, &str)],
    timeout: Duration,
    tag: &str,
) -> Result<ProcessOutcome, ToolError> {
    let log_dir = repo_root.join(LOG_DIR);
    std::fs::create_dir_all(&log_dir)
        .map_err(|err| ToolError::Io(format!("create {}: {err}", log_dir.display())))?;
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis())
        .unwrap_or_default();
    let safe_tag: String = tag
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || ch == '_' || ch == '-' {
                ch
            } else {
                '_'
            }
        })
        .collect();
    let log_path = log_dir.join(format!("{safe_tag}-{stamp}.log"));

    let stdout = std::fs::File::create(&log_path)
        .map_err(|err| ToolError::Io(format!("create {}: {err}", log_path.display())))?;
    let stderr = stdout
        .try_clone()
        .map_err(|err| ToolError::Io(format!("clone log handle: {err}")))?;

    let started = Instant::now();
    let mut cmd = Command::new(program);
    cmd.args(args)
        .current_dir(repo_root)
        .stdin(Stdio::null())
        .stdout(Stdio::from(stdout))
        .stderr(Stdio::from(stderr));
    for (k, v) in envs {
        cmd.env(k, v);
    }
    let mut child = match cmd.spawn() {
        Ok(child) => child,
        Err(err) => {
            return Ok(ProcessOutcome {
                status: ExecStatus::SpawnError,
                exit_code: None,
                duration: started.elapsed(),
                log_path,
                log: String::new(),
                spawn_error: Some(format!("spawn {program}: {err}")),
            })
        }
    };

    let mut timed_out = false;
    let exit_code = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status.code(),
            Ok(None) => {
                if started.elapsed() >= timeout {
                    timed_out = true;
                    let _ = child.kill();
                    let _ = child.wait();
                    break None;
                }
                std::thread::sleep(Duration::from_millis(25));
            }
            Err(err) => {
                return Ok(ProcessOutcome {
                    status: ExecStatus::SpawnError,
                    exit_code: None,
                    duration: started.elapsed(),
                    log_path,
                    log: String::new(),
                    spawn_error: Some(format!("wait {program}: {err}")),
                })
            }
        }
    };

    let log = std::fs::read_to_string(&log_path).unwrap_or_default();
    let status = if timed_out {
        ExecStatus::Timeout
    } else if exit_code == Some(0) {
        ExecStatus::Passed
    } else {
        ExecStatus::Failed
    };
    Ok(ProcessOutcome {
        status,
        exit_code,
        duration: started.elapsed(),
        log_path,
        log,
        spawn_error: None,
    })
}

/// Compact, structured view of a lane log.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct OutputSummary {
    pub summary_lines: Vec<String>,
    pub failing_tests: Vec<String>,
    pub first_error: Option<String>,
    pub tail: Vec<String>,
    pub truncated: bool,
}

/// Extracts the parts an agent needs from a lane log.
pub fn summarize(log: &str, tail_lines: usize) -> OutputSummary {
    let lines: Vec<&str> = log.lines().collect();
    let mut summary_lines = Vec::new();
    let mut failing_tests: Vec<String> = Vec::new();

    for line in &lines {
        let trimmed = line.trim();
        let is_summary = trimmed.starts_with("test result:")
            || trimmed.starts_with("[fail]")
            || (trimmed.starts_with("[pass]") && summary_lines.len() < 5)
            || trimmed.contains("PASS —")
            || trimmed.contains("FAIL —")
            || trimmed.contains(" PASS ")
            || trimmed.contains(" FAIL ")
            || trimmed.starts_with("error: could not compile")
            || trimmed.starts_with("warning: build failed");
        if is_summary && summary_lines.len() < 24 {
            summary_lines.push(trimmed.to_owned());
        }
        if let Some(rest) = trimmed.strip_prefix("test ") {
            if let Some(name) = rest.strip_suffix(" ... FAILED") {
                if failing_tests.len() < 20 && !failing_tests.iter().any(|seen| seen == name) {
                    failing_tests.push(name.to_owned());
                }
            }
        }
    }

    // First error block: an `error`/`error[E0xxx]` line plus the next few lines.
    let mut first_error = None;
    for (index, line) in lines.iter().enumerate() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("error[") || trimmed.starts_with("error:") {
            let mut block = Vec::new();
            for follow in lines.iter().skip(index).take(9) {
                block.push(follow.trim_end().to_owned());
            }
            first_error = Some(block.join("\n"));
            break;
        }
    }

    let truncated = lines.len() > tail_lines;
    let tail: Vec<String> = lines
        .iter()
        .rev()
        .take(tail_lines)
        .rev()
        .map(|line| line.trim_end().to_owned())
        .collect();

    OutputSummary {
        summary_lines,
        failing_tests,
        first_error,
        tail,
        truncated,
    }
}

fn read_capped(log: &str) -> String {
    if log.len() as u64 <= MAX_LOG_READ_BYTES {
        return log.to_owned();
    }
    let mut cut = MAX_LOG_READ_BYTES as usize;
    while cut > 0 && !log.is_char_boundary(cut) {
        cut -= 1;
    }
    format!(
        "{}\n[... log truncated at {MAX_LOG_READ_BYTES} bytes ...]",
        &log[..cut]
    )
}

/// Shared runner: resolves, executes, and shapes one lane run.
fn execute_lane(
    repo_root: &Path,
    lane: &ResolvedLane,
    timeout: Option<u64>,
    tail_lines: usize,
) -> ToolResult {
    let default = lane.default_timeout_secs;
    let timeout_secs = timeout.unwrap_or(default);
    if timeout_secs == 0 || timeout_secs > MAX_TIMEOUT_SECS {
        return Err(ToolError::InvalidArguments(format!(
            "timeout must be 1..={MAX_TIMEOUT_SECS} seconds"
        )));
    }
    if !(1..=MAX_TAIL_LINES).contains(&tail_lines) {
        return Err(ToolError::InvalidArguments(format!(
            "tail_lines must be 1..={MAX_TAIL_LINES}"
        )));
    }

    let outcome = run_process(
        repo_root,
        &lane.program,
        &lane.args,
        Duration::from_secs(timeout_secs),
        &lane.id,
    )?;
    let summary = summarize(&read_capped(&outcome.log), tail_lines);
    let relative_log = outcome
        .log_path
        .strip_prefix(repo_root)
        .map(|path| path.display().to_string())
        .unwrap_or_else(|_| outcome.log_path.display().to_string());

    to_text(&json!({
        "lane": lane.id,
        "command": lane.command_line(),
        "cwd": repo_root.display().to_string(),
        "status": outcome.status.label(),
        "exit_code": outcome.exit_code,
        "duration_ms": outcome.duration.as_millis() as u64,
        "timeout_secs": timeout_secs,
        "exit_criteria": lane.exit_criteria,
        "spawn_error": outcome.spawn_error,
        "summary_lines": summary.summary_lines,
        "failing_tests": summary.failing_tests,
        "first_error": summary.first_error,
        "tail": summary.tail,
        "tail_truncated": summary.truncated,
        "log_path": relative_log,
    }))
}

fn timeout_argument(arguments: &Value) -> Result<Option<u64>, ToolError> {
    match arguments.get("timeout") {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Number(number)) => number
            .as_u64()
            .map(Some)
            .ok_or_else(|| ToolError::InvalidArguments("timeout must be an integer".to_owned())),
        Some(_) => Err(ToolError::InvalidArguments(
            "timeout must be an integer".to_owned(),
        )),
    }
}

fn tail_argument(arguments: &Value) -> Result<usize, ToolError> {
    match arguments.get("tail_lines") {
        None | Some(Value::Null) => Ok(DEFAULT_TAIL_LINES),
        Some(Value::Number(number)) => number
            .as_u64()
            .map(|value| value as usize)
            .ok_or_else(|| ToolError::InvalidArguments("tail_lines must be an integer".to_owned())),
        Some(_) => Err(ToolError::InvalidArguments(
            "tail_lines must be an integer".to_owned(),
        )),
    }
}

/// The exec lane tool: `{ "lane": "...", "timeout": 600, "tail_lines": 60 }`.
pub fn run_lane(repo_root: &Path, arguments: &Value) -> ToolResult {
    let lane_id = optional_str(arguments, "lane")?
        .ok_or_else(|| ToolError::InvalidArguments("lane is required".to_owned()))?;
    let lane = resolve_lane(repo_root, lane_id)?;
    let timeout = timeout_argument(arguments)?;
    let tail_lines = tail_argument(arguments)?;
    execute_lane(repo_root, &lane, timeout, tail_lines)
}

/// `gallery_verify()` — the gallery lane as its own tool.
pub fn gallery_verify(repo_root: &Path, arguments: &Value) -> ToolResult {
    let lane = resolve_lane(repo_root, "gallery_verify")?;
    let timeout = timeout_argument(arguments)?;
    let tail_lines = tail_argument(arguments)?;
    execute_lane(repo_root, &lane, timeout, tail_lines)
}

/// `example_run(name, args)` — headless mock walkthrough runs only.
pub fn example_run(repo_root: &Path, arguments: &Value) -> ToolResult {
    let name = optional_str(arguments, "name")?
        .ok_or_else(|| ToolError::InvalidArguments("name is required".to_owned()))?;
    if let Some(gui) = name.strip_prefix("gui_") {
        return Err(ToolError::InvalidArguments(format!(
            "{name} would open an interactive window; this tier only runs mock_* walkthroughs (for {gui}, run the GUI example manually or use check_examples)"
        )));
    }
    if !is_valid_example_name(name) {
        return Err(ToolError::InvalidArguments(format!(
            "example_run takes a mock_* example name, got {name:?}"
        )));
    }

    let mut lane = resolve_lane(repo_root, &format!("example_run:{name}"))?;
    let extra: Vec<String> = match arguments.get("args") {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::Array(values)) => values
            .iter()
            .map(|value| {
                value.as_str().map(str::to_owned).ok_or_else(|| {
                    ToolError::InvalidArguments(
                        "example args must be an array of strings".to_owned(),
                    )
                })
            })
            .collect::<Result<Vec<String>, ToolError>>()?,
        Some(_) => {
            return Err(ToolError::InvalidArguments(
                "args must be an array of strings".to_owned(),
            ))
        }
    };
    validate_example_args(&extra)?;
    if !extra.is_empty() {
        lane.args.push("--".to_owned());
        lane.args.extend(extra);
    }

    let timeout = timeout_argument(arguments)?;
    let tail_lines = tail_argument(arguments)?;
    execute_lane(repo_root, &lane, timeout, tail_lines)
}

/// Scenario name validation: letters, digits, `_`, `-`, and (for `e2e_run`
/// filters only) `:`.
fn validate_scenario_name(name: &str, allow_colon: bool) -> Result<(), ToolError> {
    if name.is_empty() {
        return Err(ToolError::InvalidArguments(
            "scenario must not be empty".to_owned(),
        ));
    }
    for ch in name.chars() {
        let ok = ch.is_ascii_alphanumeric() || ch == '_' || ch == '-' || (allow_colon && ch == ':');
        if !ok {
            return Err(ToolError::InvalidArguments(format!(
                "scenario filter contains disallowed character: {ch:?}"
            )));
        }
    }
    Ok(())
}

/// The E2E artifact root, matching `HarnessConfig`: `NATIVE_GUI_E2E_ARTIFACTS_DIR`
/// (relative to the repository root when not absolute), else `target/native-gui-e2e`.
pub fn e2e_artifacts_root(repo_root: &Path) -> PathBuf {
    match std::env::var("NATIVE_GUI_E2E_ARTIFACTS_DIR") {
        Ok(dir) if !dir.trim().is_empty() => {
            let path = PathBuf::from(dir);
            if path.is_absolute() {
                path
            } else {
                repo_root.join(path)
            }
        }
        _ => repo_root.join("target").join("native-gui-e2e"),
    }
}

/// `e2e_run(scenario, backend, suite, timeout, tail_lines)` - runs E2E scenarios headlessly.
///
/// `suite` selects the native-gui-mock lib unit suite (default) or
/// `apps/native-gui-examples/tests/e2e_reference_suites.rs`.
pub fn e2e_run(repo_root: &Path, arguments: &Value) -> ToolResult {
    let scenario = optional_str(arguments, "scenario")?;
    let backend = optional_str(arguments, "backend")?;
    let suite = optional_str(arguments, "suite")?.unwrap_or("lib");
    let timeout_secs = timeout_argument(arguments)?.unwrap_or(300);
    let tail_lines = tail_argument(arguments)?;

    let (suite_label, lane_id) = match suite.trim().to_ascii_lowercase().as_str() {
        "lib" => ("lib", "e2e_lib_tests"),
        "reference" | "reference_suites" | "integration" => ("reference", "e2e_reference_suites"),
        other => {
            return Err(ToolError::InvalidArguments(format!(
                "invalid suite '{other}': expected 'lib' or 'reference'"
            )))
        }
    };
    // Keep tool execution and verification_plan's package selection identical.
    let mut args = resolve_lane(repo_root, lane_id)?.args;

    if let Some(sc) = &scenario {
        validate_scenario_name(sc, true)?;
        args.push("--".to_owned());
        args.push(sc.to_string());
    }

    let mut envs = Vec::new();
    if let Some(b) = backend {
        let b_lower = b.to_ascii_lowercase();
        match b_lower.as_str() {
            "mock" | "gtk" | "win32" | "cocoa" => envs.push(("NATIVE_GUI_E2E_BACKEND", b)),
            _ => {
                return Err(ToolError::InvalidArguments(format!(
                    "invalid backend '{b}': expected 'mock', 'gtk', 'win32', or 'cocoa'"
                )))
            }
        }
    }

    let outcome = run_process_with_env(
        repo_root,
        "cargo",
        &args,
        &envs,
        Duration::from_secs(timeout_secs),
        "e2e_run",
    )?;

    let summary = summarize(&read_capped(&outcome.log), tail_lines);
    // A cargo test-name filter that matches nothing reports "0 passed … N filtered
    // out" and exits 0; surface that instead of letting it read as a real pass.
    let no_tests_matched = scenario.is_some()
        && summary.summary_lines.iter().any(|line| {
            line.starts_with("test result: ok. 0 passed") && line.contains("filtered out")
        });
    let hint = no_tests_matched.then_some(
        "scenario matched no test; call e2e_scenarios for runnable names (registry scenario names differ from cargo test names)",
    );
    let relative_log = outcome
        .log_path
        .strip_prefix(repo_root)
        .map(|path| path.display().to_string())
        .unwrap_or_else(|_| outcome.log_path.display().to_string());

    let artifacts_dir = scenario
        .as_ref()
        .map(|s| e2e_artifacts_root(repo_root).join(s));
    let artifacts_exist = artifacts_dir.as_ref().map(|p| p.exists()).unwrap_or(false);

    to_text(&json!({
        "scenario": scenario,
        "backend": backend.unwrap_or("default"),
        "suite": suite_label,
        "command": format!("cargo {}", args.join(" ")),
        "status": outcome.status.label(),
        "exit_code": outcome.exit_code,
        "duration_ms": outcome.duration.as_millis() as u64,
        "summary_lines": summary.summary_lines,
        "failing_tests": summary.failing_tests,
        "first_error": summary.first_error,
        "tail": summary.tail,
        "log_path": relative_log,
        "artifacts_exist": artifacts_exist,
        "no_tests_matched": no_tests_matched,
        "hint": hint,
    }))
}

/// `e2e_screenshot(scenario, timeout, tail_lines)` - inspects or runs an E2E screenshot artifact.
pub fn e2e_screenshot(repo_root: &Path, arguments: &Value) -> ToolResult {
    let scenario = optional_str(arguments, "scenario")?
        .ok_or_else(|| ToolError::InvalidArguments("scenario is required".to_owned()))?;
    validate_scenario_name(scenario, false)?;

    let artifact_path = e2e_artifacts_root(repo_root)
        .join(scenario)
        .join("screenshot.png");

    if !artifact_path.exists() {
        let _ = e2e_run(repo_root, arguments)?;
    }

    if artifact_path.exists() {
        let meta = std::fs::metadata(&artifact_path)
            .map_err(|e| ToolError::Io(format!("cannot read artifact metadata: {e}")))?;
        let rel_path = artifact_path
            .strip_prefix(repo_root)
            .map(|p| p.display().to_string())
            .unwrap_or_else(|_| artifact_path.display().to_string());

        to_text(&json!({
            "scenario": scenario,
            "exists": true,
            "path": rel_path,
            "bytes": meta.len(),
        }))
    } else {
        to_text(&json!({
            "scenario": scenario,
            "exists": false,
            "path": artifact_path.display().to_string(),
            "message": "no screenshot artifact produced",
        }))
    }
}

/// `e2e_tree(scenario, timeout, tail_lines)` - inspects the widget hierarchy of an E2E scenario.
pub fn e2e_tree(repo_root: &Path, arguments: &Value) -> ToolResult {
    let scenario = optional_str(arguments, "scenario")?
        .ok_or_else(|| ToolError::InvalidArguments("scenario is required".to_owned()))?;
    validate_scenario_name(scenario, false)?;

    let tree_path = e2e_artifacts_root(repo_root)
        .join(scenario)
        .join("widget_tree.txt");

    if !tree_path.exists() {
        let _ = e2e_run(repo_root, arguments)?;
    }

    if tree_path.exists() {
        let content = std::fs::read_to_string(&tree_path)
            .map_err(|e| ToolError::Io(format!("cannot read widget_tree.txt: {e}")))?;
        let rel_path = tree_path
            .strip_prefix(repo_root)
            .map(|p| p.display().to_string())
            .unwrap_or_else(|_| tree_path.display().to_string());

        to_text(&json!({
            "scenario": scenario,
            "exists": true,
            "path": rel_path,
            "tree": content,
        }))
    } else {
        to_text(&json!({
            "scenario": scenario,
            "exists": false,
            "path": tree_path.display().to_string(),
            "message": "no widget_tree.txt artifact produced",
        }))
    }
}

/// `e2e_artifacts(scenario, timeout, tail_lines)` - lists a scenario's artifact
/// bundle and previews the error report and event log.
///
/// Runs the scenario first when the bundle is missing, matching
/// [`e2e_screenshot`] and [`e2e_tree`]. Honours `NATIVE_GUI_E2E_ARTIFACTS_DIR`.
pub fn e2e_artifacts(repo_root: &Path, arguments: &Value) -> ToolResult {
    let scenario = optional_str(arguments, "scenario")?
        .ok_or_else(|| ToolError::InvalidArguments("scenario is required".to_owned()))?;
    validate_scenario_name(scenario, false)?;
    let tail_lines = tail_argument(arguments)?;

    let dir = e2e_artifacts_root(repo_root).join(scenario);
    if !dir.is_dir() {
        let _ = e2e_run(repo_root, arguments)?;
    }

    let mut files: Vec<Value> = Vec::new();
    if dir.is_dir() {
        let mut entries: Vec<_> = std::fs::read_dir(&dir)
            .map_err(|err| ToolError::Io(format!("read {}: {err}", dir.display())))?
            .filter_map(Result::ok)
            .collect();
        entries.sort_by_key(|entry| entry.file_name());
        for entry in entries {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            files.push(json!({
                "name": entry.file_name().to_string_lossy(),
                "bytes": entry.metadata().map(|meta| meta.len()).unwrap_or(0),
            }));
        }
    }

    let read_preview = |name: &str| -> Option<String> {
        let path = dir.join(name);
        if !path.is_file() {
            return None;
        }
        std::fs::read_to_string(&path)
            .ok()
            .map(|text| read_capped(&text))
    };
    let error = read_preview("error.txt");
    let (events_tail, events_truncated) = match read_preview("events.log") {
        Some(text) => {
            let lines: Vec<&str> = text.lines().collect();
            let truncated = lines.len() > tail_lines;
            let tail = lines
                .iter()
                .rev()
                .take(tail_lines)
                .rev()
                .map(|line| (*line).to_owned())
                .collect::<Vec<_>>();
            (Some(tail), truncated)
        }
        None => (None, false),
    };

    let dir_label = dir
        .strip_prefix(repo_root)
        .map(|path| path.display().to_string())
        .unwrap_or_else(|_| dir.display().to_string());

    to_text(&json!({
        "scenario": scenario,
        "exists": dir.is_dir(),
        "dir": dir_label,
        "files": files,
        "has_screenshot": dir.join("screenshot.png").is_file(),
        "has_widget_tree": dir.join("widget_tree.txt").is_file(),
        "error": error,
        "events_tail": events_tail,
        "events_truncated": events_truncated,
    }))
}

/// Registered scenario names in one suite source file (`Scenario::new("…")` and
/// `register_fn("…")` call sites).
fn scenario_names_in(source: &str) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for marker in ["Scenario::new(\"", "register_fn(\""] {
        let mut rest = source;
        while let Some(index) = rest.find(marker) {
            let after = &rest[index + marker.len()..];
            if let Some(end) = after.find('"') {
                let name = &after[..end];
                if !name.is_empty()
                    && name
                        .chars()
                        .all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '-')
                    && !names.iter().any(|seen| seen == name)
                {
                    names.push(name.to_owned());
                }
            }
            rest = after;
        }
    }
    names
}

/// `#[test]` function names in one suite source file (the names a cargo
/// test-name filter matches).
fn test_fns_in(source: &str) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    let lines: Vec<&str> = source.lines().collect();
    for (index, line) in lines.iter().enumerate() {
        if line.trim() != "#[test]" {
            continue;
        }
        for follow in lines.iter().skip(index + 1).take(4) {
            let trimmed = follow.trim();
            if let Some(function) = trimmed.strip_prefix("fn ") {
                let name: String = function
                    .chars()
                    .take_while(|ch| ch.is_ascii_alphanumeric() || *ch == '_')
                    .collect();
                if !name.is_empty() && !names.iter().any(|seen| seen == &name) {
                    names.push(name);
                }
                break;
            }
            if trimmed.is_empty() || trimmed.starts_with("#[") {
                continue;
            }
            break;
        }
    }
    names
}

/// `e2e_scenarios` - pure discovery of registered scenario names and runnable
/// `#[test]` names.
///
/// Static scan of the suite sources so agents can find a runnable name without
/// reading source; run one with [`e2e_run`]. The `scenarios` list holds registry
/// names (`Scenario::new`/`register_fn`); the `tests` list holds the cargo
/// filter names (`#[test] fn`).
pub fn e2e_scenarios(repo_root: &Path, _arguments: &Value) -> ToolResult {
    const SOURCES: &[(&str, &str)] = &[
        ("library", "crates/native-gui-mock/src/e2e.rs"),
        ("harness", "crates/native-gui-mock/src/e2e/harness.rs"),
        ("dialog", "crates/native-gui-mock/src/e2e/dialog.rs"),
        ("gallery", "crates/native-gui-mock/src/e2e/gallery.rs"),
        ("remote", "crates/native-gui-mock/src/e2e/remote.rs"),
        ("visual", "crates/native-gui-mock/src/e2e/visual.rs"),
        ("reference", E2E_REFERENCE_SOURCE),
    ];
    let mut suites: Vec<Value> = Vec::new();
    let mut all: Vec<String> = Vec::new();
    for (suite, rel) in SOURCES {
        let path = repo_root.join(rel);
        let text = std::fs::read_to_string(&path)
            .map_err(|err| ToolError::Io(format!("read {}: {err}", path.display())))?;
        let scenarios = scenario_names_in(&text);
        let tests = test_fns_in(&text);
        if scenarios.is_empty() && tests.is_empty() {
            continue;
        }
        all.extend(tests.iter().cloned());
        suites.push(json!({
            "suite": suite,
            "path": rel,
            "package": if *suite == "reference" { "native-gui-examples" } else { "native-gui-mock" },
            "run_suite": if *suite == "reference" { "reference" } else { "lib" },
            "scenarios": scenarios,
            "tests": tests,
        }));
    }
    all.sort();
    all.dedup();
    to_text(&json!({
        "count": all.len(),
        "tests": all,
        "suites": suites,
        "note": "`tests` are cargo test-name filters usable as e2e_run's scenario; `scenarios` are the registry names used inside those tests",
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repo() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(Path::parent)
            .expect("repo root")
            .to_path_buf()
    }

    fn plan(changed: &[&str]) -> Value {
        let text = verification_plan(&repo(), &json!({ "changed_paths": changed }))
            .expect("plan must succeed");
        serde_json::from_str(&text).expect("plan payload is JSON")
    }

    fn lane_ids_of(payload: &Value) -> Vec<String> {
        payload["lanes"]
            .as_array()
            .expect("lanes array")
            .iter()
            .filter_map(|lane| lane["id"].as_str().map(str::to_owned))
            .collect()
    }

    #[test]
    fn plan_routes_a_backend_doc_and_example_change_set() {
        let payload = plan(&[
            "crates/native-gui-win32/src/lib.rs",
            "docs/backlog.md",
            "apps/native-gui-examples/examples/gui_text_editor.rs",
        ]);
        let lanes = lane_ids_of(&payload);
        assert!(lanes.contains(&"lib_tests_win32".to_owned()), "{lanes:?}");
        assert!(
            lanes.contains(&"check_examples_win32".to_owned()),
            "{lanes:?}"
        );
        assert!(lanes.contains(&"mock_tests".to_owned()), "{lanes:?}");
        assert!(lanes.contains(&"backlog_check".to_owned()), "{lanes:?}");
        assert!(lanes.contains(&"check_examples".to_owned()), "{lanes:?}");
        assert!(lanes.contains(&"example_coverage".to_owned()), "{lanes:?}");
        assert!(payload["paths_without_lanes"]
            .as_array()
            .unwrap()
            .is_empty());

        // The backend lane carries its platform reason on a Windows host.
        let backend = payload["lanes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|lane| lane["id"] == "lib_tests_win32")
            .expect("win32 lane");
        assert_eq!(backend["platforms"], "windows");
        assert_eq!(backend["available_on_this_host"], cfg!(windows));
        if !cfg!(windows) {
            assert!(backend["unavailable_reason"]
                .as_str()
                .unwrap()
                .contains("windows"));
        }
    }

    #[test]
    fn plan_unions_rules_and_marks_unknown_paths() {
        let payload = plan(&[
            "apps/native-gui-examples/examples/mock_text_editor.rs",
            "weird/thing.txt",
        ]);
        let lanes = lane_ids_of(&payload);
        assert!(lanes.contains(&"mock_tests".to_owned()), "{lanes:?}");
        assert!(lanes.contains(&"example_coverage".to_owned()), "{lanes:?}");
        assert!(
            lanes.contains(&"example_run:mock_text_editor".to_owned()),
            "{lanes:?}"
        );
        let unknown = payload["paths_without_lanes"].as_array().unwrap();
        assert_eq!(unknown.len(), 1);
        assert_eq!(unknown[0], "weird/thing.txt");
        assert!(payload["notes"]
            .as_array()
            .unwrap()
            .iter()
            .any(|note| note.as_str().unwrap().contains("no rule")));
    }

    #[test]
    fn plan_routes_e2e_sources_and_suites_to_e2e_lanes() {
        let payload = plan(&[
            "crates/native-gui-mock/src/e2e.rs",
            "crates/native-gui-mock/src/e2e/harness.rs",
            E2E_REFERENCE_SOURCE,
            "crates/native-gui/tests/gtk_contracts.rs",
        ]);
        let lanes = lane_ids_of(&payload);
        assert!(lanes.contains(&"e2e_lib_tests".to_owned()), "{lanes:?}");
        assert!(
            lanes.contains(&"e2e_examples_check".to_owned()),
            "{lanes:?}"
        );
        assert!(
            lanes.contains(&"e2e_reference_suites".to_owned()),
            "{lanes:?}"
        );
        assert!(lanes.contains(&"gtk_e2e_contract".to_owned()), "{lanes:?}");
        // The generic rules still apply.
        assert!(lanes.contains(&"mock_tests".to_owned()), "{lanes:?}");
        assert!(lanes.contains(&"check_tests_win32".to_owned()), "{lanes:?}");
        assert!(payload["paths_without_lanes"]
            .as_array()
            .unwrap()
            .is_empty());
        // The GTK contract lane is Linux-only and reports why elsewhere.
        let contract = payload["lanes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|lane| lane["id"] == "gtk_e2e_contract")
            .expect("gtk contract lane");
        assert_eq!(contract["platforms"], "linux");
        assert_eq!(
            contract["available_on_this_host"],
            cfg!(target_os = "linux")
        );
    }

    #[test]
    fn plan_routes_gtk_backend_to_native_e2e_contract() {
        let payload = plan(&["crates/native-gui-gtk/src/lib.rs"]);
        let lanes = lane_ids_of(&payload);
        for lane in ["gtk_lib_check", "gtk_examples_check", "gtk_e2e_contract"] {
            assert!(lanes.contains(&lane.to_owned()), "{lanes:?}");
        }
    }

    #[test]
    fn plan_selects_exact_lanes_for_real_workspace_packages() {
        let shared = ["mock_tests", "check_examples", "clippy"];
        let cases: &[(&str, &[&str])] = &[
            ("crates/native-gui-core/src/ui.rs", &shared),
            ("crates/native-gui/src/lib.rs", &shared),
            ("crates/native-gui-mock/src/lib.rs", &shared),
            ("crates/native-gui-core/Cargo.toml", &shared),
            ("apps/native-gui-examples/Cargo.toml", &shared),
            ("apps/native-gui-examples/src/lib.rs", &shared),
            (
                "crates/native-gui-win32/src/lib.rs",
                &[
                    "lib_tests_win32",
                    "check_examples_win32",
                    "mock_tests",
                    "check_examples",
                    "clippy",
                ],
            ),
            (
                "crates/native-gui-gtk/src/lib.rs",
                &[
                    "gtk_lib_check",
                    "gtk_examples_check",
                    "gtk_e2e_contract",
                    "mock_tests",
                    "check_examples",
                    "clippy",
                ],
            ),
            (
                "crates/native-gui-cocoa/src/lib.rs",
                &[
                    "cocoa_cross_check",
                    "mock_tests",
                    "check_examples",
                    "clippy",
                ],
            ),
            (
                "apps/native-gui-examples/examples/gui_text_editor.rs",
                &["check_examples", "example_coverage", "mock_tests", "clippy"],
            ),
            (
                "apps/native-gui-examples/examples/mock_text_editor.rs",
                &[
                    "mock_tests",
                    "example_coverage",
                    "check_examples",
                    "clippy",
                    "example_run:mock_text_editor",
                ],
            ),
            (
                "apps/native-gui-examples/examples/common/text_editor_core.rs",
                &[
                    "e2e_lib_tests",
                    "e2e_reference_suites",
                    "mock_tests",
                    "check_examples",
                    "check_tests_win32",
                    "clippy",
                ],
            ),
            (
                "crates/native-gui-mock/src/e2e/remote.rs",
                &[
                    "mock_tests",
                    "check_examples",
                    "e2e_lib_tests",
                    "e2e_examples_check",
                    "clippy",
                ],
            ),
            (
                E2E_REFERENCE_SOURCE,
                &[
                    "e2e_reference_suites",
                    "check_tests_win32",
                    "mock_tests",
                    "check_examples",
                    "clippy",
                ],
            ),
            (
                "crates/native-gui/tests/gtk_contracts.rs",
                &[
                    "mock_tests",
                    "check_examples",
                    "clippy",
                    "gtk_e2e_contract",
                    "check_tests_win32",
                ],
            ),
        ];
        for (path, expected) in cases {
            assert!(
                repo().join(path).is_file(),
                "live workspace fixture missing: {path}"
            );
            let payload = plan(&[path]);
            let mut actual = lane_ids_of(&payload);
            actual.sort();
            let mut expected: Vec<_> = expected.iter().map(|id| id.to_string()).collect();
            expected.sort();
            assert_eq!(actual, expected, "{path}");
            assert_eq!(payload["paths_without_lanes"], json!([]), "{path}");
        }
    }

    #[test]
    fn retired_root_paths_do_not_dispatch_workspace_lanes() {
        let paths = [
            "src/ui.rs",
            "src/backend/linux_gtk.rs",
            "src/e2e.rs",
            "examples/mock_notepad.rs",
            "tests/e2e_reference_suites.rs",
            "crates/native-gui-core-other/src/ui.rs",
            "apps/native-gui-examples-other/examples/mock_notepad.rs",
        ];
        let payload = plan(&paths);
        assert_eq!(lane_ids_of(&payload), Vec::<String>::new());
        assert_eq!(payload["paths_without_lanes"], json!(paths));
    }

    #[test]
    fn workspace_commands_and_original_timeouts_are_exact() {
        let cases = [
            ("mock_tests", "cargo test -p native-gui-core -p native-gui-mock -p native-gui -p native-gui-examples", 1200),
            ("nextest_ci", "cargo nextest run -p native-gui-core -p native-gui-mock -p native-gui -p native-gui-examples --profile ci", 1200),
            ("check_examples", "cargo check -p native-gui-examples --examples", 900),
            ("lib_tests_win32", "cargo test -p native-gui-win32 -p native-gui --features native-gui/windows-backend --lib", 1800),
            ("check_examples_win32", "cargo check -p native-gui-examples --examples --features windows-backend", 900),
            ("check_tests_win32", "cargo check -p native-gui-core -p native-gui-mock -p native-gui-win32 -p native-gui -p native-gui-examples --target x86_64-pc-windows-msvc --features native-gui/windows-backend,native-gui-examples/windows-backend --tests", 900),
            ("e2e_lib_tests", "cargo test -p native-gui-mock --features e2e --lib", 1800),
            ("e2e_reference_suites", "cargo test -p native-gui-examples --features e2e --test e2e_reference_suites", 900),
            ("e2e_examples_check", "cargo check -p native-gui-examples --examples --features e2e", 900),
            ("gtk_lib_check", "cargo check -p native-gui-gtk -p native-gui --features native-gui/gtk-backend --lib", 900),
            ("gtk_examples_check", "cargo check -p native-gui-examples --examples --features gtk-backend", 900),
            ("gtk_e2e_contract", "xvfb-run -a cargo test -p native-gui --features gtk-backend,e2e --test gtk_contracts -- --nocapture", 1800),
            ("cocoa_cross_check", "cargo check -p native-gui-cocoa -p native-gui --target aarch64-apple-darwin --lib --features native-gui/cocoa-backend", 1200),
            ("clippy", "cargo clippy -p native-gui-core -p native-gui-mock -p native-gui -p native-gui-examples --all-targets -- -D warnings", 1200),
            ("example_run:mock_text_editor", "cargo run -p native-gui-examples --example mock_text_editor", 600),
        ];
        for (id, command, timeout) in cases {
            let lane = resolve_lane(&repo(), id).expect("lane resolves");
            assert_eq!(lane.command_line(), command, "{id}");
            assert_eq!(lane.default_timeout_secs, timeout, "{id}");
        }
    }

    #[test]
    fn workspace_example_resolution_preserves_name_and_missing_file_guards() {
        for id in [
            "example_run:gui_text_editor",
            "example_run:mock_../text_editor",
            "example_run:mock_text_editor.rs",
            "example_run:mock_text_editor/child",
            "example_run:mock_nonexistent_mcp_fixture",
        ] {
            assert!(
                matches!(
                    resolve_lane(&repo(), id),
                    Err(ToolError::InvalidArguments(_))
                ),
                "{id}"
            );
        }
        // A retired root-level example is not an executable fallback.
        let root = std::env::temp_dir().join(format!(
            "native-gui-mcp-retired-example-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(root.join("examples")).unwrap();
        std::fs::write(root.join("examples/mock_old.rs"), "").unwrap();
        let err = resolve_lane(&root, "example_run:mock_old").unwrap_err();
        assert!(err
            .message()
            .replace('\\', "/")
            .contains("apps/native-gui-examples/examples/mock_old.rs"));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn plan_does_not_flag_a_path_whose_lanes_an_earlier_path_already_covered() {
        let payload = plan(&[
            "crates/native-gui-mock/src/e2e.rs",
            "crates/native-gui-mock/src/e2e/harness.rs",
        ]);
        assert!(payload["paths_without_lanes"]
            .as_array()
            .unwrap()
            .is_empty());
        let lanes = lane_ids_of(&payload);
        assert_eq!(
            lanes.iter().filter(|id| *id == "e2e_lib_tests").count(),
            1,
            "{lanes:?}"
        );
    }

    #[test]
    fn e2e_lanes_resolve_to_shell_free_commands() {
        let lib = resolve_lane(&repo(), "e2e_lib_tests").expect("lane resolves");
        assert_eq!(
            lib.command_line(),
            "cargo test -p native-gui-mock --features e2e --lib"
        );
        let suites = resolve_lane(&repo(), "e2e_reference_suites").expect("lane resolves");
        assert_eq!(
            suites.command_line(),
            "cargo test -p native-gui-examples --features e2e --test e2e_reference_suites"
        );
        let contract = resolve_lane(&repo(), "gtk_e2e_contract").expect("lane resolves");
        assert_eq!(contract.program, "xvfb-run");
        assert_eq!(
            contract.command_line(),
            "xvfb-run -a cargo test -p native-gui --features gtk-backend,e2e --test gtk_contracts -- --nocapture"
        );
        assert!(!contract.command_line().contains(';'));
    }

    #[test]
    fn plan_is_explicitly_empty_for_prose_only_changes() {
        let payload = plan(&["README.md", "docs/team-notes.md"]);
        assert_eq!(lane_ids_of(&payload).len(), 0);
        assert!(payload["paths_without_lanes"]
            .as_array()
            .unwrap()
            .is_empty());
    }

    #[test]
    fn plan_offers_script_test_lanes_only_when_the_fixture_suite_exists() {
        let payload = plan(&["scripts/check_backlog.py", "scripts/no_such_checker.py"]);
        let lanes = lane_ids_of(&payload);
        assert!(
            lanes.contains(&"script_test:check_backlog".to_owned()),
            "{lanes:?}"
        );
        assert!(
            !lanes.contains(&"script_test:no_such_checker".to_owned()),
            "{lanes:?}"
        );
        // The lane must be a single runnable path, not `python scripts <file>`.
        let lane = resolve_lane(&repo(), "script_test:check_backlog").expect("lane resolves");
        assert_eq!(lane.command_line(), "python scripts/check_backlog_test.py");
    }

    #[test]
    fn plan_routes_skill_trees_to_the_parity_checker() {
        let payload = plan(&[".agents/skills/add-widget/SKILL.md"]);
        let lanes = lane_ids_of(&payload);
        assert!(
            lanes.contains(&"script_test:check_skill_parity".to_owned()),
            "{lanes:?}"
        );
        assert!(payload["paths_without_lanes"]
            .as_array()
            .unwrap()
            .is_empty());
    }

    #[test]
    fn plan_routes_customization_files_to_the_lint() {
        let payload = plan(&["AGENTS.md", ".github/agents/backlog-dev.agent.md"]);
        let lanes = lane_ids_of(&payload);
        assert!(
            lanes.contains(&"script_test:check_agent_customization".to_owned()),
            "{lanes:?}"
        );
        assert!(payload["paths_without_lanes"]
            .as_array()
            .unwrap()
            .is_empty());
    }

    #[test]
    fn plan_routes_mcp_server_changes_to_both_mcp_lanes() {
        let payload = plan(&["tools/mcp/src/verify.rs"]);
        let lanes = lane_ids_of(&payload);
        assert!(lanes.contains(&"mcp_tests".to_owned()), "{lanes:?}");
        assert!(lanes.contains(&"mcp_stdio_smoke".to_owned()), "{lanes:?}");
        assert!(payload["paths_without_lanes"]
            .as_array()
            .unwrap()
            .is_empty());
    }

    #[test]
    fn plan_routes_e2e_consumed_cores_to_the_e2e_lanes() {
        let payload = plan(&["apps/native-gui-examples/examples/common/text_editor_core.rs"]);
        let lanes = lane_ids_of(&payload);
        assert!(lanes.contains(&"e2e_lib_tests".to_owned()), "{lanes:?}");
        assert!(
            lanes.contains(&"e2e_reference_suites".to_owned()),
            "{lanes:?}"
        );
        // The generic shared-core rule still applies.
        assert!(lanes.contains(&"mock_tests".to_owned()), "{lanes:?}");
        assert!(payload["paths_without_lanes"]
            .as_array()
            .unwrap()
            .is_empty());

        // A sibling e2e test file must not claim the reference-suite lane.
        let sibling = plan(&["crates/native-gui/tests/e2e_gallery_scenarios.rs"]);
        let sibling_lanes = lane_ids_of(&sibling);
        assert!(
            !sibling_lanes.contains(&"e2e_reference_suites".to_owned()),
            "{sibling_lanes:?}"
        );
    }

    #[test]
    fn plan_rejects_malformed_arguments() {
        for arguments in [
            json!({}),
            json!({ "changed_paths": [] }),
            json!({ "changed_paths": [7] }),
        ] {
            let err = verification_plan(&repo(), &arguments).expect_err("must reject");
            assert!(matches!(err, ToolError::InvalidArguments(_)), "{err:?}");
        }
    }

    #[test]
    fn run_lane_rejects_unknown_and_unpinned_commands() {
        let err = run_lane(&repo(), &json!({ "lane": "rm -rf /" })).expect_err("must reject");
        assert_eq!(err.kind(), "invalid_arguments");
        assert!(err.message().contains("unknown lane"));

        let err = run_lane(&repo(), &json!({})).expect_err("must reject");
        assert_eq!(err.kind(), "invalid_arguments");

        let err = run_lane(&repo(), &json!({ "lane": "gallery_verify", "timeout": 0 }))
            .expect_err("must reject");
        assert_eq!(err.kind(), "invalid_arguments");

        let err = run_lane(
            &repo(),
            &json!({ "lane": "example_run:mock_text_editor", "tail_lines": 99_999 }),
        )
        .expect_err("must reject");
        assert_eq!(err.kind(), "invalid_arguments");
    }

    #[test]
    fn example_run_refuses_gui_examples_and_loose_arguments() {
        let err =
            example_run(&repo(), &json!({ "name": "gui_text_editor" })).expect_err("must reject");
        assert_eq!(err.kind(), "invalid_arguments");
        assert!(err.message().contains("interactive window"));

        let err = example_run(
            &repo(),
            &json!({ "name": "mock_text_editor", "args": ["$(rm)"] }),
        )
        .expect_err("must reject");
        assert_eq!(err.kind(), "invalid_arguments");

        let err = example_run(&repo(), &json!({ "name": "not_a_mock" })).expect_err("must reject");
        assert_eq!(err.kind(), "invalid_arguments");

        // A valid mock walkthrough resolves to a pinned cargo command.
        let lane = resolve_lane(&repo(), "example_run:mock_text_editor").expect("lane resolves");
        assert_eq!(
            lane.command_line(),
            "cargo run -p native-gui-examples --example mock_text_editor"
        );
        assert_eq!(lane.program, "cargo");
    }

    #[test]
    fn every_static_lane_resolves_to_an_allowlisted_program() {
        for id in lane_ids() {
            let lane = resolve_lane(&repo(), id).expect("lane resolves");
            assert!(
                lane.program == "cargo" || lane.program == "python" || lane.program == "xvfb-run",
                "{id} uses unexpected program {}",
                lane.program
            );
            assert!(!lane.args.iter().any(|arg| arg.contains(';')), "{id}");
            assert!(lane.default_timeout_secs <= MAX_TIMEOUT_SECS, "{id}");
        }
        // The gallery tool and lane agree on the exact command.
        let gallery = resolve_lane(&repo(), "gallery_verify").unwrap();
        assert_eq!(
            gallery.command_line(),
            "python scripts/update_screenshot_gallery.py --verify"
        );
        // The stdio smoke lane drives the real server script, not the unit suite.
        let smoke = resolve_lane(&repo(), "mcp_stdio_smoke").unwrap();
        assert_eq!(smoke.command_line(), "python scripts/mcp_stdio_smoke.py");
        // The aggregate hygiene lane wraps the single entry point.
        let hygiene = resolve_lane(&repo(), "hygiene_all").unwrap();
        assert_eq!(hygiene.command_line(), "python scripts/check_all.py");
    }

    #[test]
    fn summarize_extracts_cargo_test_failures() {
        let log = "\
   Compiling native-gui v0.1.1
    Finished `test` profile
running 3 tests
test alpha ... ok
test beta ... FAILED
test gamma ... FAILED

failures:

---- beta stdout ----
thread 'beta' panicked at src/lib.rs:10:5:
assertion failed

failures:
    beta
    gamma

error: test failed, to rerun pass `--lib`
test result: FAILED. 1 passed; 2 failed; 0 ignored; 0 measured; 0 filtered out
";
        let summary = summarize(log, 5);
        assert_eq!(summary.failing_tests, vec!["beta", "gamma"]);
        assert!(summary
            .summary_lines
            .iter()
            .any(|line| line.starts_with("test result: FAILED")));
        assert!(summary
            .first_error
            .as_deref()
            .unwrap()
            .starts_with("error: test failed"));
        assert_eq!(summary.tail.len(), 5);
        assert!(summary.truncated);
    }

    #[test]
    fn summarize_reads_walkthrough_pass_fail_lines() {
        let log = "\
[pass] new document is empty and clean
[fail] typing burst commits as one undo step
mock_notepad FAIL — 1 scenario(s) failed
";
        let summary = summarize(log, 40);
        assert!(summary
            .summary_lines
            .iter()
            .any(|line| line.contains("FAIL — 1 scenario")));
        assert!(summary
            .summary_lines
            .iter()
            .any(|line| line == "[fail] typing burst commits as one undo step"));
        assert!(!summary.truncated);
    }

    #[cfg(windows)]
    #[test]
    fn run_process_captures_output_exit_code_and_timeout() {
        let root = std::env::temp_dir().join(format!("native-gui-mcp-exec-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();

        let ok = run_process(
            &root,
            "cmd",
            &["/C".to_owned(), "echo hello-lane".to_owned()],
            Duration::from_secs(30),
            "unit_echo",
        )
        .expect("spawn");
        assert_eq!(ok.status, ExecStatus::Passed);
        assert_eq!(ok.exit_code, Some(0));
        assert!(ok.log.contains("hello-lane"));
        assert!(ok.log_path.is_file());

        let failed = run_process(
            &root,
            "cmd",
            &["/C".to_owned(), "exit 3".to_owned()],
            Duration::from_secs(30),
            "unit_exit",
        )
        .expect("spawn");
        assert_eq!(failed.status, ExecStatus::Failed);
        assert_eq!(failed.exit_code, Some(3));

        let killed = run_process(
            &root,
            "cmd",
            &["/C".to_owned(), "ping -n 6 127.0.0.1 >nul".to_owned()],
            Duration::from_secs(1),
            "unit_timeout",
        )
        .expect("spawn");
        assert_eq!(killed.status, ExecStatus::Timeout);
        assert!(killed.duration < Duration::from_secs(5));

        let _ = std::fs::remove_dir_all(&root);
    }

    #[cfg(unix)]
    #[test]
    fn run_process_captures_output_exit_code_and_timeout() {
        let root = std::env::temp_dir().join(format!("native-gui-mcp-exec-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();

        let ok = run_process(
            &root,
            "sh",
            &["-c".to_owned(), "echo hello-lane".to_owned()],
            Duration::from_secs(30),
            "unit_echo",
        )
        .expect("spawn");
        assert_eq!(ok.status, ExecStatus::Passed);
        assert!(ok.log.contains("hello-lane"));

        let killed = run_process(
            &root,
            "sh",
            &["-c".to_owned(), "sleep 5".to_owned()],
            Duration::from_secs(1),
            "unit_timeout",
        )
        .expect("spawn");
        assert_eq!(killed.status, ExecStatus::Timeout);
        assert!(killed.duration < Duration::from_secs(5));

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn e2e_tools_argument_validation() {
        let repo = repo();

        // 1. e2e_run rejects invalid scenario characters
        let bad_run = e2e_run(&repo, &json!({ "scenario": "foo; rm -rf /" }));
        assert!(matches!(bad_run, Err(ToolError::InvalidArguments(_))));

        // 2. e2e_run rejects unknown backend
        let bad_backend = e2e_run(&repo, &json!({ "backend": "invalid_backend" }));
        assert!(matches!(bad_backend, Err(ToolError::InvalidArguments(_))));

        // 3. e2e_screenshot requires scenario
        let missing_sc = e2e_screenshot(&repo, &json!({}));
        assert!(matches!(missing_sc, Err(ToolError::InvalidArguments(_))));

        // 4. e2e_screenshot rejects invalid characters
        let bad_sc = e2e_screenshot(&repo, &json!({ "scenario": "foo/bar" }));
        assert!(matches!(bad_sc, Err(ToolError::InvalidArguments(_))));

        // 5. e2e_tree requires scenario
        let missing_tree_sc = e2e_tree(&repo, &json!({}));
        assert!(matches!(
            missing_tree_sc,
            Err(ToolError::InvalidArguments(_))
        ));

        // 6. e2e_run rejects an unknown suite before spawning anything
        let bad_suite = e2e_run(&repo, &json!({ "suite": "nightly" }));
        assert!(matches!(bad_suite, Err(ToolError::InvalidArguments(_))));

        // 7. e2e_artifacts requires a scenario and rejects invalid characters
        assert!(matches!(
            e2e_artifacts(&repo, &json!({})),
            Err(ToolError::InvalidArguments(_))
        ));
        assert!(matches!(
            e2e_artifacts(&repo, &json!({ "scenario": "foo/bar" })),
            Err(ToolError::InvalidArguments(_))
        ));
    }

    #[test]
    fn e2e_artifacts_lists_and_previews_a_bundle() {
        // The tool reads NATIVE_GUI_E2E_ARTIFACTS_DIR when set; skip rather than
        // assert against a redirected root.
        if std::env::var_os("NATIVE_GUI_E2E_ARTIFACTS_DIR").is_some() {
            return;
        }
        let root =
            std::env::temp_dir().join(format!("native-gui-mcp-artifacts-{}", std::process::id()));
        let dir = root.join("target").join("native-gui-e2e").join("demo_flow");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("error.txt"),
            "Error: boom\n\nSteps executed (1):\n1. open\n",
        )
        .unwrap();
        std::fs::write(dir.join("events.log"), "[000] a\n[001] b\n[002] c\n").unwrap();
        std::fs::write(dir.join("widget_tree.txt"), "Window\n").unwrap();
        std::fs::write(dir.join("screenshot.png"), [0u8, 1, 2]).unwrap();

        let text = e2e_artifacts(&root, &json!({ "scenario": "demo_flow", "tail_lines": 2 }))
            .expect("bundle lists");
        let payload: Value = serde_json::from_str(&text).expect("json");
        assert_eq!(payload["exists"], true);
        assert_eq!(payload["has_screenshot"], true);
        assert_eq!(payload["has_widget_tree"], true);
        let names: Vec<&str> = payload["files"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|file| file["name"].as_str())
            .collect();
        assert!(names.contains(&"error.txt"), "{names:?}");
        assert!(names.contains(&"events.log"), "{names:?}");
        assert!(payload["error"].as_str().unwrap().contains("boom"));
        let tail = payload["events_tail"].as_array().unwrap();
        assert_eq!(tail.len(), 2);
        assert_eq!(tail[1], "[002] c");
        assert_eq!(payload["events_truncated"], true);

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn e2e_scenarios_discovers_reference_suite_names() {
        let text = e2e_scenarios(&repo(), &json!({})).expect("discovery succeeds");
        let payload: Value = serde_json::from_str(&text).expect("json");
        let tests: Vec<&str> = payload["tests"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(Value::as_str)
            .collect();
        // Runnable cargo filter names, including the reference suite tests.
        assert!(tests.contains(&"e2e_reference_textpad_suite"), "{tests:?}");
        assert!(
            tests.contains(&"e2e_reference_todo_board_suite"),
            "{tests:?}"
        );
        assert!(
            tests.contains(&"e2e_reference_dialog_flows_suite"),
            "{tests:?}"
        );
        // Registry names live per suite.
        let reference = payload["suites"]
            .as_array()
            .unwrap()
            .iter()
            .find(|suite| suite["suite"] == "reference")
            .expect("reference suite");
        let registry: Vec<&str> = reference["scenarios"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(Value::as_str)
            .collect();
        assert!(registry.contains(&"textpad_e2e_flow"), "{registry:?}");
        assert!(registry.contains(&"todo_board_e2e_flow"), "{registry:?}");
        assert!(registry.contains(&"dialog_flows_e2e"), "{registry:?}");
        assert_eq!(reference["path"], E2E_REFERENCE_SOURCE);
        assert_eq!(reference["package"], "native-gui-examples");
        assert_eq!(reference["run_suite"], "reference");
        let mut live_tests = Vec::new();
        for suite in payload["suites"].as_array().unwrap() {
            let path = suite["path"].as_str().unwrap();
            let source = std::fs::read_to_string(repo().join(path)).expect("live suite source");
            let names = test_fns_in(&source);
            assert_eq!(suite["tests"], json!(names), "{path}");
            assert_eq!(
                suite["scenarios"],
                json!(scenario_names_in(&source)),
                "{path}"
            );
            live_tests.extend(names);
            if suite["suite"] != "reference" {
                assert!(path.starts_with("crates/native-gui-mock/src/e2e"));
                assert_eq!(suite["package"], "native-gui-mock");
                assert_eq!(suite["run_suite"], "lib");
            }
        }
        live_tests.sort();
        live_tests.dedup();
        assert_eq!(payload["tests"], json!(live_tests));
        assert_eq!(payload["count"], live_tests.len());
        assert!(payload["suites"]
            .as_array()
            .unwrap()
            .iter()
            .any(|suite| suite["suite"] == "remote"));
        assert!(payload["suites"]
            .as_array()
            .unwrap()
            .iter()
            .any(|suite| suite["suite"] == "library"));
        // The scanner never invents names containing whitespace or punctuation.
        assert!(tests.iter().all(|name| name
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')));
    }

    #[test]
    fn e2e_discovery_requires_current_workspace_sources() {
        let root = std::env::temp_dir().join(format!(
            "native-gui-mcp-missing-scenarios-{}",
            std::process::id()
        ));
        let missing = e2e_scenarios(&root, &json!({})).unwrap_err();
        assert_eq!(missing.kind(), "io");
        assert!(missing
            .message()
            .contains("crates/native-gui-mock/src/e2e.rs"));

        for file in [
            "e2e.rs",
            "e2e/harness.rs",
            "e2e/dialog.rs",
            "e2e/gallery.rs",
            "e2e/remote.rs",
            "e2e/visual.rs",
        ] {
            let path = root.join("crates/native-gui-mock/src").join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, "#[test]\nfn mock_fixture() {}\n").unwrap();
        }
        let missing_reference = e2e_scenarios(&root, &json!({})).unwrap_err();
        assert_eq!(missing_reference.kind(), "io");
        assert!(missing_reference.message().contains(E2E_REFERENCE_SOURCE));
        let reference = root.join(E2E_REFERENCE_SOURCE);
        std::fs::create_dir_all(reference.parent().unwrap()).unwrap();
        std::fs::write(reference, "#[test]\nfn reference_fixture() {}\n").unwrap();
        let payload: Value =
            serde_json::from_str(&e2e_scenarios(&root, &json!({})).unwrap()).unwrap();
        assert_eq!(
            payload["tests"],
            json!(["mock_fixture", "reference_fixture"])
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn test_fns_in_only_reads_annotated_functions() {
        let source = "\
#[test]
fn alpha() {}

#[cfg(windows)]
#[test]
fn beta_windows() {}

fn helper() {}
";
        assert_eq!(test_fns_in(source), vec!["alpha", "beta_windows"]);
    }

    #[test]
    fn e2e_artifacts_root_defaults_to_target_native_gui_e2e() {
        if std::env::var_os("NATIVE_GUI_E2E_ARTIFACTS_DIR").is_some() {
            return;
        }
        let root = PathBuf::from("C:/repo");
        assert_eq!(
            e2e_artifacts_root(&root),
            root.join("target").join("native-gui-e2e")
        );
    }
}
