//! Action-showcase tours for data applications (B-1039):
//! Every documented action of gui_log_viewer, gui_http_inspector, gui_job_runner,
//! gui_spreadsheet, and gui_process_monitor replays headlessly on Mock, lands in its
//! expected state, and exercises all toolbar/menu buttons.

#[path = "../examples/common/showcase.rs"]
#[allow(dead_code)]
mod showcase;

#[path = "../examples/common/showcase_data_apps.rs"]
mod showcase_data_apps;

use std::collections::{BTreeSet, HashSet};

use native_gui::app::App;
use native_gui::backend::mock::MockBackend;
use native_gui::{GuiResult, MenuItemId, Ui, UiEvent, WidgetId, WidgetKind};
use showcase::{Step, Tour};
use showcase_data_apps::*;

type MockUi = Ui<MockBackend>;

/// One showcased app: how to build it fresh and how to deliver an event.
trait Harness: Sized + 'static {
    fn fresh(ui: &mut MockUi) -> GuiResult<Self>;
    fn dispatch(&mut self, ui: &mut MockUi, event: UiEvent) -> GuiResult<()>;
    fn tour() -> Tour<Self>;
    fn menu_twin(&self, _item: MenuItemId) -> Option<WidgetId> {
        None
    }
}

impl Harness for ShowcaseLogViewerApp {
    fn fresh(ui: &mut MockUi) -> GuiResult<Self> {
        let mut app = ShowcaseLogViewerApp::new();
        App::<MockBackend>::build(&mut app, ui)?;
        Ok(app)
    }

    fn dispatch(&mut self, ui: &mut MockUi, event: UiEvent) -> GuiResult<()> {
        App::<MockBackend>::update(self, ui, event).map(|_| ())
    }

    fn tour() -> Tour<Self> {
        log_viewer_tour()
    }
}

impl Harness for http_inspector::InspectorApp {
    fn fresh(ui: &mut MockUi) -> GuiResult<Self> {
        let mut app = create_showcase_http_inspector();
        app.build(ui)?;
        seed_http_inspector(&mut app, ui)?;
        Ok(app)
    }

    fn dispatch(&mut self, ui: &mut MockUi, event: UiEvent) -> GuiResult<()> {
        self.handle_event(ui, &event)
    }

    fn tour() -> Tour<Self> {
        http_inspector_tour()
    }
}

impl Harness for JobRunnerApp {
    fn fresh(ui: &mut MockUi) -> GuiResult<Self> {
        let proxy = ui.task_proxy();
        let mut app = create_showcase_job_runner(Some(proxy));
        app.build(ui)?;
        Ok(app)
    }

    fn dispatch(&mut self, ui: &mut MockUi, event: UiEvent) -> GuiResult<()> {
        self.handle_event(ui, &event)
    }

    fn tour() -> Tour<Self> {
        job_runner_tour()
    }

    fn menu_twin(&self, item: MenuItemId) -> Option<WidgetId> {
        let ids = self.ids?;
        if item == ids.menu.mi_run {
            Some(ids.run_btn)
        } else if item == ids.menu.mi_stop {
            Some(ids.stop_btn)
        } else if item == ids.menu.mi_clear {
            Some(ids.clear_btn)
        } else if item == ids.menu.mi_new_job {
            Some(ids.new_job_btn)
        } else if item == ids.menu.mi_add_job {
            Some(ids.add_job_btn)
        } else if item == ids.menu.mi_save_job {
            Some(ids.save_job_btn)
        } else {
            None
        }
    }
}

impl Harness for ShowcaseSpreadsheetApp {
    fn fresh(ui: &mut MockUi) -> GuiResult<Self> {
        let mut app = ShowcaseSpreadsheetApp::new();
        App::<MockBackend>::build(&mut app, ui)?;
        Ok(app)
    }

    fn dispatch(&mut self, ui: &mut MockUi, event: UiEvent) -> GuiResult<()> {
        App::<MockBackend>::update(self, ui, event).map(|_| ())
    }

    fn tour() -> Tour<Self> {
        spreadsheet_tour()
    }

    fn menu_twin(&self, item: MenuItemId) -> Option<WidgetId> {
        let menu = self.inner.menu_ids()?;
        if item == menu.mi_copy {
            self.copy
        } else {
            None
        }
    }
}

impl Harness for ProcessMonitorApp {
    fn fresh(ui: &mut MockUi) -> GuiResult<Self> {
        let proxy = ui.task_proxy();
        let mut app = create_showcase_process_monitor();
        app.set_proxy(proxy);
        app.build(ui)?;
        Ok(app)
    }

    fn dispatch(&mut self, ui: &mut MockUi, event: UiEvent) -> GuiResult<()> {
        self.handle_event(ui, &event)
    }

    fn tour() -> Tour<Self> {
        process_monitor_tour()
    }
}

struct Run<A> {
    ui: MockUi,
    app: A,
    events: Vec<UiEvent>,
}

fn run_step<A: Harness>(step: &Step<A>) -> Run<A> {
    let mut ui = Ui::new(MockBackend::default());
    let mut app = A::fresh(&mut ui).expect("fresh build");
    let events = showcase::replay(&mut app, &mut ui, step, A::dispatch)
        .unwrap_or_else(|error| panic!("step '{}' failed to replay: {error}", step.id));
    Run { ui, app, events }
}

fn text_of(ui: &MockUi, id: WidgetId) -> String {
    ui.widget(id)
        .and_then(|spec| spec.text.clone())
        .unwrap_or_default()
}

fn check_expectations<A: Harness>() {
    let tour = A::tour();
    let mut seen = BTreeSet::new();
    assert!(!tour.steps.is_empty(), "{}: empty tour", tour.app);
    for step in &tour.steps {
        assert!(
            seen.insert(step.id),
            "{}: duplicate step id '{}'",
            tour.app,
            step.id
        );
        assert!(
            step.id
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'),
            "{}: step id '{}' must be kebab-case (it names a PNG)",
            tour.app,
            step.id
        );
        let run = run_step(step);
        // Only the starting-state step may dispatch nothing.
        assert!(
            !run.events.is_empty() || step.id == "overview",
            "{}/{}: dispatched nothing",
            tour.app,
            step.id
        );
        if let Some(expect) = &step.expect {
            let widget = (expect.widget)(&run.app).expect("expect widget exists");
            let text = text_of(&run.ui, widget);
            assert!(
                text.contains(expect.contains),
                "{}/{}: expected '{}' in {:?}",
                tour.app,
                step.id,
                expect.contains,
                text
            );
        }
    }
}

/// Every menu item and every Button / FileChooserDialog must be exercised by
/// some step, be a toolbar twin, or carry a written exclusion.
fn check_coverage<A: Harness>() {
    let tour = A::tour();
    let mut menus = HashSet::<MenuItemId>::new();
    let mut clicks = HashSet::<WidgetId>::new();
    for step in &tour.steps {
        for event in run_step(step).events {
            match event {
                UiEvent::MenuItemSelected { item_id, .. } => {
                    menus.insert(item_id);
                }
                UiEvent::Clicked { widget_id } | UiEvent::SelectionChanged { widget_id, .. } => {
                    clicks.insert(widget_id);
                }
                _ => {}
            }
        }
    }

    let mut ui = Ui::new(MockBackend::default());
    let app = A::fresh(&mut ui).expect("fresh build");
    let excluded = |label: &str| tour.exclusions.iter().any(|e| e.label == label);
    let twin = |label: &str| tour.twins.iter().any(|(button, _)| *button == label);
    let slots: HashSet<MenuItemId> = ui.backend().menu_submenu_slots.values().copied().collect();

    let mut missing = Vec::new();
    for (item, label) in &ui.backend().menu_item_text {
        let covered_twin = app.menu_twin(*item).is_some_and(|id| clicks.contains(&id));
        if !slots.contains(item) && !menus.contains(item) && !covered_twin && !excluded(label) {
            missing.push(format!("menu item '{label}'"));
        }
    }
    for spec in ui.e2e_widget_specs() {
        if !matches!(
            spec.kind,
            WidgetKind::Button | WidgetKind::FileChooserDialog
        ) {
            continue;
        }
        let is_log_entry = spec
            .parent
            .and_then(|row| ui.widget(row))
            .and_then(|row| row.parent)
            .and_then(|parent| ui.widget(parent))
            .is_some_and(|parent| {
                parent.kind == WidgetKind::Container
                    && parent.text.as_deref() == Some("Log entries")
            });
        if is_log_entry {
            continue;
        }
        let label = spec.text.clone().unwrap_or_default();
        if !clicks.contains(&spec.id) && !twin(&label) && !excluded(&label) {
            missing.push(format!("{:?} '{label}'", spec.kind));
        }
    }
    missing.sort();
    assert!(
        missing.is_empty(),
        "{}: actions with no showcase step, twin, or exclusion: {missing:#?}",
        tour.app
    );
}

// ----------------------------------------------------------------------------
// Tests: Log Viewer
// ----------------------------------------------------------------------------

#[test]
fn log_viewer_tour_replays_with_expected_results() {
    check_expectations::<ShowcaseLogViewerApp>();
}

#[test]
fn log_viewer_tour_covers_every_action() {
    check_coverage::<ShowcaseLogViewerApp>();
}

// ----------------------------------------------------------------------------
// Tests: HTTP Inspector
// ----------------------------------------------------------------------------

#[test]
fn http_inspector_tour_replays_with_expected_results() {
    check_expectations::<http_inspector::InspectorApp>();
}

#[test]
fn http_inspector_tour_covers_every_action() {
    check_coverage::<http_inspector::InspectorApp>();
}

// ----------------------------------------------------------------------------
// Tests: Job Runner
// ----------------------------------------------------------------------------

#[test]
fn job_runner_tour_replays_with_expected_results() {
    check_expectations::<JobRunnerApp>();
}

#[test]
fn job_runner_tour_covers_every_action() {
    check_coverage::<JobRunnerApp>();
}

#[test]
fn job_runner_defines_and_edits_jobs() {
    let mut ui = Ui::new(MockBackend::default());
    let mut app = JobRunnerApp::fresh(&mut ui).expect("fresh build");
    let ids = app.ids.expect("job runner UI IDs");

    app.handle_event(
        &mut ui,
        &UiEvent::Clicked {
            widget_id: ids.new_job_btn,
        },
    )
    .expect("start new job");
    let original_count = app.runner.jobs.len();
    app.handle_event(
        &mut ui,
        &UiEvent::Clicked {
            widget_id: ids.add_job_btn,
        },
    )
    .expect("reject blank job");
    assert_eq!(app.runner.jobs.len(), original_count);
    assert!(text_of(&ui, ids.status_label).contains("Enter a job name"));

    ui.set_text(ids.job_name_input, "docs-check")
        .expect("set job name");
    ui.set_text(ids.job_command_input, "cargo")
        .expect("set job command");
    ui.set_text(ids.job_args_input, "doc --workspace --no-deps")
        .expect("set job arguments");
    app.handle_event(
        &mut ui,
        &UiEvent::Clicked {
            widget_id: ids.add_job_btn,
        },
    )
    .expect("add job");

    let added = app.runner.selected_job().expect("new job selected");
    assert_eq!(added.id, job_runner::JobId(7));
    assert_eq!(added.name, "docs-check");
    assert_eq!(added.command, "cargo");
    assert_eq!(added.args, ["doc", "--workspace", "--no-deps"]);

    app.handle_event(
        &mut ui,
        &UiEvent::SelectionChanged {
            widget_id: ids.jobs_list,
            selected: None,
            index: Some(2),
        },
    )
    .expect("select existing job");
    ui.set_text(ids.job_name_input, "clippy-strict")
        .expect("set edited name");
    ui.set_text(ids.job_command_input, "cargo")
        .expect("set edited command");
    ui.set_text(ids.job_args_input, "clippy --workspace")
        .expect("set edited arguments");
    app.handle_event(
        &mut ui,
        &UiEvent::Clicked {
            widget_id: ids.save_job_btn,
        },
    )
    .expect("save job");

    let edited = app.runner.selected_job().expect("edited job selected");
    assert_eq!(edited.name, "clippy-strict");
    assert_eq!(edited.args, ["clippy", "--workspace"]);
    assert_eq!(edited.status, job_runner::JobStatus::Pending);
    assert!(edited.log_buffer.is_empty());
}

// ----------------------------------------------------------------------------
// Tests: Spreadsheet
// ----------------------------------------------------------------------------

#[test]
fn spreadsheet_tour_replays_with_expected_results() {
    check_expectations::<ShowcaseSpreadsheetApp>();
}

#[test]
fn spreadsheet_tour_covers_every_action() {
    check_coverage::<ShowcaseSpreadsheetApp>();
}

// ----------------------------------------------------------------------------
// Tests: Process Monitor
// ----------------------------------------------------------------------------

#[test]
fn process_monitor_tour_replays_with_expected_results() {
    check_expectations::<ProcessMonitorApp>();
}

#[test]
fn process_monitor_tour_covers_every_action() {
    check_coverage::<ProcessMonitorApp>();
}

// ----------------------------------------------------------------------------
// Tests: Sample Fixture Richness
// ----------------------------------------------------------------------------

#[test]
fn showcase_data_sample_fixtures_are_rich() {
    let logs = create_showcase_log_envelopes();
    assert!(
        logs.len() >= 20,
        "Log viewer showcase data requires >= 20 entries, found {}",
        logs.len()
    );

    let col = create_showcase_request_collection();
    assert!(
        col.requests.len() >= 4,
        "HTTP inspector showcase collection requires >= 4 endpoints, found {}",
        col.requests.len()
    );

    let resp = create_showcase_http_response();
    assert_eq!(resp.status_code, 200);
    assert!(!resp.headers.is_empty());
    assert!(!resp.timeline.events.is_empty());

    let jobs = create_showcase_jobs();
    assert!(
        jobs.len() >= 5,
        "Job runner requires >= 5 jobs, found {}",
        jobs.len()
    );
    assert!(jobs
        .iter()
        .any(|j| j.status == job_runner::JobStatus::Succeeded));
    assert!(jobs
        .iter()
        .any(|j| j.status == job_runner::JobStatus::Running));
    assert!(jobs
        .iter()
        .any(|j| j.status == job_runner::JobStatus::Failed));

    let tour_ss = spreadsheet_tour();
    assert!(
        !tour_ss.steps.is_empty(),
        "Spreadsheet tour must define actions"
    );

    let pm = create_showcase_process_monitor();
    assert!(
        !pm.command_line.is_empty(),
        "Process monitor prefill must not be empty"
    );
}

#[test]
fn job_runner_copy_and_save_log_preserve_selected_output() {
    use native_gui::Backend;
    let mut ui = Ui::new(MockBackend::default());
    let mut app = create_showcase_job_runner(None);
    app.build(&mut ui).unwrap();
    let ids = app.ids.unwrap();
    let expected = app.runner.selected_job().unwrap().full_log_text();
    app.handle_event(
        &mut ui,
        &UiEvent::Clicked {
            widget_id: ids.copy_log_btn,
        },
    )
    .unwrap();
    assert_eq!(
        ui.backend_mut().clipboard_text().unwrap().as_deref(),
        Some(expected.as_str())
    );
    let path = std::env::temp_dir().join(format!("suite-job-log-{}.txt", std::process::id()));
    app.handle_event(
        &mut ui,
        &UiEvent::SelectionChanged {
            widget_id: ids.save_log_btn,
            index: None,
            selected: Some(path.to_string_lossy().into()),
        },
    )
    .unwrap();
    assert_eq!(std::fs::read_to_string(&path).unwrap(), expected);
    std::fs::remove_file(path).unwrap();
    app.stop();
}

// ----------------------------------------------------------------------------
// Tests: Process Monitor kill / kill tree on a scripted multi-process job
// ----------------------------------------------------------------------------

fn pm_pump(
    ui: &mut MockUi,
    app: &mut ProcessMonitorApp,
    until: impl Fn(&MockUi, &ProcessMonitorApp) -> bool,
) {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while !until(ui, app) && std::time::Instant::now() < deadline {
        let _ = ui.drain_task_commands();
        while let Ok(Some(event)) = ui.poll_event() {
            app.handle_event(ui, &event).expect("dispatch");
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

fn pm_rows(ui: &MockUi, app: &ProcessMonitorApp) -> Vec<String> {
    ui.widget(app.tree_list.expect("tree list"))
        .map(|spec| spec.data_list_items.clone())
        .unwrap_or_default()
}

fn pm_confirm(ui: &mut MockUi, app: &mut ProcessMonitorApp, confirmed: bool) {
    let token = app
        .pending_kill
        .as_ref()
        .expect("a confirm dialog is pending")
        .token;
    app.handle_event(ui, &UiEvent::DialogResponse { token, confirmed })
        .expect("dialog response");
}

#[test]
fn process_monitor_kills_a_child_then_the_tree_with_confirmation() {
    use showcase_data_apps::process_monitor::{
        out, scripted_job_tree, ProcessPlan, ScriptedJobPids, ScriptedStep,
    };
    let p = ScriptedJobPids::current();

    let mut ui = Ui::new(MockBackend::default());
    let mut app = ProcessMonitorApp::fresh(&mut ui).expect("fresh");
    app.plan_override = Some(ProcessPlan::ScriptedTree {
        steps: vec![
            out("building"),
            ScriptedStep::Wait(std::time::Duration::from_secs(30)),
        ],
        tree: scripted_job_tree(),
        deny: vec![],
    });
    let status = app.status.expect("status");
    app.handle_event(
        &mut ui,
        &UiEvent::Clicked {
            widget_id: app.start_button.expect("start"),
        },
    )
    .expect("start");
    pm_pump(&mut ui, &mut app, |ui, app| pm_rows(ui, app).len() == 5);
    assert_eq!(
        pm_rows(&ui, &app)[4],
        format!("  {}  tail  (ppid {})", p.tail, p.root)
    );

    // Select `tail` (row 4) and Kill it — declined first, then confirmed.
    let tree_list = app.tree_list.expect("tree list");
    app.handle_event(
        &mut ui,
        &UiEvent::SelectionChanged {
            widget_id: tree_list,
            selected: None,
            index: Some(4),
        },
    )
    .expect("select");
    assert_eq!(app.selected_pid, Some(p.tail));
    let kill = app.kill_button.expect("kill");
    app.handle_event(&mut ui, &UiEvent::Clicked { widget_id: kill })
        .expect("kill");
    let (_, title, message) = ui
        .backend()
        .confirm_requests
        .last()
        .cloned()
        .expect("confirm shown");
    assert_eq!(title, "Kill process");
    let token = app.pending_kill.as_ref().unwrap().token;
    app.handle_event(
        &mut ui,
        &UiEvent::DialogResponse {
            token: token.wrapping_add(1),
            confirmed: true,
        },
    )
    .unwrap();
    assert_eq!(
        app.pending_kill.as_ref().unwrap().token,
        token,
        "unrelated confirmation is ignored"
    );
    let requests = ui.backend().confirm_requests.len();
    app.handle_event(&mut ui, &UiEvent::Clicked { widget_id: kill })
        .unwrap();
    assert_eq!(
        ui.backend().confirm_requests.len(),
        requests,
        "do not replace a pending confirmation"
    );
    assert!(
        message.contains(&format!("PID {} (tail)", p.tail)),
        "dialog names the process: {message}"
    );
    pm_confirm(&mut ui, &mut app, false);
    assert_eq!(text_of(&ui, status), "kill cancelled");
    assert_eq!(pm_rows(&ui, &app).len(), 5, "declined kill touches nothing");

    app.handle_event(&mut ui, &UiEvent::Clicked { widget_id: kill })
        .expect("kill");
    pm_confirm(&mut ui, &mut app, true);
    assert_eq!(
        text_of(&ui, status),
        format!(
            "killed PID {} (tail) via scripted kill — 1 process(es) signaled",
            p.tail
        )
    );
    assert_eq!(pm_rows(&ui, &app).len(), 4);

    // Kill tree with nothing selected targets the job root.
    app.handle_event(
        &mut ui,
        &UiEvent::Clicked {
            widget_id: app.kill_tree_button.expect("kill tree"),
        },
    )
    .expect("kill tree");
    let (_, title, message) = ui
        .backend()
        .confirm_requests
        .last()
        .cloned()
        .expect("confirm shown");
    assert_eq!(title, "Kill process tree");
    assert!(
        message.contains(&format!("PID {} (sh) and its 3 descendant", p.root)),
        "{message}"
    );
    pm_confirm(&mut ui, &mut app, true);
    pm_pump(&mut ui, &mut app, |_, app| app.running.is_none());
    assert!(app.running.is_none(), "the killed run finished");
    assert!(pm_rows(&ui, &app).is_empty(), "no processes remain");
    assert_eq!(
        text_of(&ui, status),
        format!(
            "killed tree of PID {} (sh) via scripted kill — 4 process(es) signaled — 1 line(s)",
            p.root
        )
    );
}

#[test]
fn process_monitor_selection_uses_displayed_rows_and_never_falls_back_to_root() {
    use showcase_data_apps::process_monitor::{
        scripted_job_tree, ProcessPlan, ScriptedJobPids, ScriptedStep,
    };
    let p = ScriptedJobPids::current();
    let mut ui = Ui::new(MockBackend::default());
    let mut app = ProcessMonitorApp::fresh(&mut ui).expect("fresh");
    app.plan_override = Some(ProcessPlan::ScriptedTree {
        steps: vec![ScriptedStep::Wait(std::time::Duration::from_secs(30))],
        tree: scripted_job_tree(),
        deny: vec![],
    });
    let start = app.start_button.unwrap();
    app.handle_event(&mut ui, &UiEvent::Clicked { widget_id: start })
        .unwrap();
    pm_pump(&mut ui, &mut app, |ui, app| pm_rows(ui, app).len() == 5);
    let control = app.running.as_ref().unwrap().control.clone().unwrap();
    // The worker cache advances before the UI consumes its queued refresh.
    control.kill(p.rustc_a).unwrap();
    control.refresh();
    app.handle_event(
        &mut ui,
        &UiEvent::SelectionChanged {
            widget_id: app.tree_list.unwrap(),
            selected: None,
            index: Some(3),
        },
    )
    .unwrap();
    assert_eq!(
        app.selected_pid,
        Some(p.rustc_b),
        "displayed row 3, not newer cached row 3"
    );
    control.kill(p.rustc_b).unwrap();
    control.refresh();
    let kill = app.kill_button.unwrap();
    let requests = ui.backend().confirm_requests.len();
    app.handle_event(&mut ui, &UiEvent::Clicked { widget_id: kill })
        .unwrap();
    assert_eq!(
        ui.backend().confirm_requests.len(),
        requests,
        "an expired selection must not silently retarget the root"
    );
    assert!(control.refresh().iter().any(|row| row.pid == p.root));
    app.cleanup();
}
