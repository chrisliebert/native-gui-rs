//! Headless walkthrough and verification tests for the job runner & build dashboard.
//!
//! Verifies:
//! - Job queuing and bounded concurrency enforcement.
//! - Status transitions (Pending -> Running -> Succeeded / Failed / Cancelled).
//! - Per-job status pills and elapsed timer tracking.
//! - ANSI escape parsing (`parse_ansi`, `ansi_to_text_runs`) and stripping (`strip_ansi`).
//! - Log streaming and buffer capacity bounding.
//! - Headless Mock UI layout creation, interaction, and widget updates.

#![allow(unused_imports)]

#[path = "common/job_runner.rs"]
mod job_runner;

use job_runner::*;
use native_gui::backend::mock::MockBackend;
use native_gui::{Color, GuiResult, Ui};
use std::thread;
use std::time::{Duration, Instant};

#[test]
fn test_job_status_pills_and_invariants() {
    assert_eq!(JobStatus::Pending.pill(), "[⏳ PENDING]");
    assert_eq!(JobStatus::Running.pill(), "[▶ RUNNING]");
    assert_eq!(JobStatus::Succeeded.pill(), "[✔ PASS]");
    assert_eq!(JobStatus::Failed.pill(), "[✖ FAIL]");
    assert_eq!(JobStatus::Cancelled.pill(), "[⊘ CANCEL]");

    assert!(JobStatus::Pending.is_pending());
    assert!(!JobStatus::Pending.is_running());
    assert!(!JobStatus::Pending.is_terminal());

    assert!(!JobStatus::Running.is_pending());
    assert!(JobStatus::Running.is_running());
    assert!(!JobStatus::Running.is_terminal());

    assert!(JobStatus::Succeeded.is_terminal());
    assert!(JobStatus::Failed.is_terminal());
    assert!(JobStatus::Cancelled.is_terminal());
}

#[test]
fn test_elapsed_timer_formatting() {
    assert_eq!(format_duration(Duration::from_millis(0)), "0.0s");
    assert_eq!(format_duration(Duration::from_millis(400)), "0.4s");
    assert_eq!(format_duration(Duration::from_millis(3200)), "3.2s");
    assert_eq!(format_duration(Duration::from_secs(65)), "1m 05.0s");
    assert_eq!(format_duration(Duration::from_secs(125)), "2m 05.0s");

    let mut job = Job::new(JobId(1), "test", "cargo", &["check"]);
    assert_eq!(job.elapsed(), Duration::ZERO);
    assert_eq!(job.formatted_elapsed(), "0.0s");

    job.status = JobStatus::Running;
    job.start_time = Some(Instant::now());
    // Running job elapsed time is non-negative
    assert!(job.elapsed() >= Duration::ZERO);

    job.status = JobStatus::Succeeded;
    job.duration = Duration::from_millis(1500);
    assert_eq!(job.elapsed(), Duration::from_millis(1500));
    assert_eq!(job.formatted_elapsed(), "1.5s");
}

#[test]
fn test_ansi_color_stripping() {
    // Plain string
    assert_eq!(strip_ansi("plain text"), "plain text");

    // Standard 3-bit / 4-bit SGR color codes
    let colored = "\x1b[31mRed text\x1b[0m and \x1b[32mGreen text\x1b[0m";
    assert_eq!(strip_ansi(colored), "Red text and Green text");

    // Combined SGR parameters (bold, yellow on blue)
    let complex_sgr = "\x1b[1;33;44mBold Yellow on Blue\x1b[0m normal";
    assert_eq!(strip_ansi(complex_sgr), "Bold Yellow on Blue normal");

    // OSC sequence (e.g. window title setting)
    let osc = "\x1b]0;Title\x07Clean output";
    assert_eq!(strip_ansi(osc), "Clean output");

    // CSI control sequences (cursor move, erase line)
    let csi_misc = "\x1b[2K\x1b[HRefreshed line";
    assert_eq!(strip_ansi(csi_misc), "Refreshed line");

    // Cargo compiler message with ANSI colors
    let cargo_log =
        "\x1b[32m   Compiling\x1b[0m Native GUI v1.0.0 (\x1b[1m/home/chris/native-gui\x1b[0m)";
    assert_eq!(
        strip_ansi(cargo_log),
        "   Compiling Native GUI v1.0.0 (/home/chris/native-gui)"
    );
}

#[test]
fn test_ansi_color_parsing_and_text_runs() {
    let input = "\x1b[31mRed\x1b[0m \x1b[1;32mBold Green\x1b[0m plain";
    let spans = parse_ansi(input);

    assert_eq!(spans.len(), 4);
    assert_eq!(spans[0].text, "Red");
    assert_eq!(spans[0].fg, Some(Color::rgb(205, 49, 49)));
    assert!(!spans[0].bold);

    assert_eq!(spans[1].text, " ");
    assert_eq!(spans[1].fg, None);

    assert_eq!(spans[2].text, "Bold Green");
    assert_eq!(spans[2].fg, Some(Color::rgb(13, 188, 121)));
    assert!(spans[2].bold);

    assert_eq!(spans[3].text, " plain");
    assert_eq!(spans[3].fg, None);
    assert!(!spans[3].bold);

    // Test conversion to TextRuns
    let (plain_text, runs) = ansi_to_text_runs(input);
    assert_eq!(plain_text, "Red Bold Green plain");
    assert_eq!(runs.len(), 2);
    assert_eq!(runs[0].range, 0..3); // "Red"
    assert_eq!(runs[0].style.fg_color, Some(Color::rgb(205, 49, 49)));
    assert_eq!(runs[1].range, 4..14); // "Bold Green"
    assert!(runs[1].style.bold);
    assert_eq!(runs[1].style.fg_color, Some(Color::rgb(13, 188, 121)));
}

#[test]
fn test_job_log_buffering_and_capping() {
    let mut job = Job::new(JobId(1), "build", "cargo", &["build"]);
    job.max_log_lines = 3;

    job.append_log(StreamKind::Stdout, "\x1b[32mLine 1\x1b[0m");
    job.append_log(StreamKind::Stderr, "Line 2 warning");
    job.append_log(StreamKind::Stdout, "Line 3 ok");

    assert_eq!(job.log_buffer.len(), 3);
    assert_eq!(job.log_buffer[0].text, "Line 1");
    assert_eq!(job.log_buffer[1].text, "Line 2 warning");
    assert_eq!(job.log_buffer[2].text, "Line 3 ok");

    // Overflow drops oldest line
    job.append_log(StreamKind::Stdout, "Line 4 done");
    assert_eq!(job.log_buffer.len(), 3);
    assert_eq!(job.log_buffer[0].text, "Line 2 warning");
    assert_eq!(job.log_buffer[1].text, "Line 3 ok");
    assert_eq!(job.log_buffer[2].text, "Line 4 done");

    let full_text = job.full_log_text();
    assert!(full_text.contains("[err] Line 2 warning"));
    assert!(full_text.contains("[out] Line 3 ok"));
    assert!(full_text.contains("[out] Line 4 done"));
}

#[test]
fn test_bounded_concurrency_queue_ordering() {
    let jobs = vec![
        Job::new(JobId(1), "job-1", "cmd", &[]),
        Job::new(JobId(2), "job-2", "cmd", &[]),
        Job::new(JobId(3), "job-3", "cmd", &[]),
        Job::new(JobId(4), "job-4", "cmd", &[]),
        Job::new(JobId(5), "job-5", "cmd", &[]),
    ];

    let mut runner = JobRunner::new(jobs, 2);
    runner.set_use_simulated(true);

    assert_eq!(runner.active_count(), 0);
    assert_eq!(runner.pending_count(), 5);

    // Start with concurrency limit = 2
    runner.start_all(None);

    // Exactly 2 jobs are launched
    assert_eq!(runner.active_count(), 2);
    assert_eq!(runner.pending_count(), 3);
    assert_eq!(
        runner.find_job(JobId(1)).unwrap().status,
        JobStatus::Running
    );
    assert_eq!(
        runner.find_job(JobId(2)).unwrap().status,
        JobStatus::Running
    );
    assert_eq!(
        runner.find_job(JobId(3)).unwrap().status,
        JobStatus::Pending
    );

    // Stop all cancels both active and all pending
    runner.stop_all();
    assert_eq!(runner.cancelled_count(), 5);
    assert_eq!(runner.pending_count(), 0);
    assert_eq!(runner.active_count(), 2); // workers still being cancelled

    // Reset restores all to Pending
    runner.reset_all();
    assert_eq!(runner.pending_count(), 5);
    assert_eq!(runner.cancelled_count(), 0);
}

#[test]
fn test_concurrency_limit_adjustment() {
    let mut runner = JobRunner::new(default_demo_jobs(), 2);
    assert_eq!(runner.concurrency_limit, 2);

    runner.set_concurrency_limit(0); // clamps to 1
    assert_eq!(runner.concurrency_limit, 1);

    runner.set_concurrency_limit(20); // clamps to 16
    assert_eq!(runner.concurrency_limit, 16);

    runner.set_concurrency_limit(4);
    assert_eq!(runner.concurrency_limit, 4);
}

#[test]
fn test_user_configured_job_runs_its_command_in_showcase_mode() {
    let mut runner = JobRunner::new(Vec::new(), 1);
    runner.set_use_simulated(true);
    runner
        .add_job(
            "missing-command-check",
            "__native_gui_missing_command_for_test__",
            "",
        )
        .expect("add configured job");

    runner.start_all(None);
    let deadline = Instant::now() + Duration::from_secs(5);
    while runner.is_running || runner.active_count() > 0 {
        runner.drain_messages(None);
        assert!(
            Instant::now() < deadline,
            "configured command launch test timed out"
        );
        thread::sleep(Duration::from_millis(5));
    }

    assert_eq!(runner.failed_count(), 1);
    assert_eq!(
        runner
            .selected_job()
            .expect("configured job remains selected")
            .status,
        JobStatus::Failed
    );
}

#[test]
fn test_headless_mock_ui_creation_and_refresh() {
    let mut ui = Ui::new(MockBackend::default());
    let runner = JobRunner::new(default_demo_jobs(), 2);

    let ids = build_job_runner_ui(&mut ui, &runner).expect("build UI");

    assert!(ui.widget(ids.window).is_some());
    assert!(ui.widget(ids.jobs_list).is_some());
    assert!(ui.widget(ids.log_text_area).is_some());
    assert!(ui.widget(ids.run_btn).is_some());
    assert!(ui.widget(ids.stop_btn).is_some());
    assert!(ui.widget(ids.clear_btn).is_some());

    // Verify initial rows populated
    let items = ui
        .widget(ids.jobs_list)
        .map(|spec| spec.data_list_items.clone())
        .unwrap_or_default();
    assert_eq!(items.len(), 6);
    assert!(items[0].contains("#1"));
    assert!(items[0].contains("[⏳ PENDING]"));

    // Verify initial button states
    assert_eq!(ui.widget(ids.run_btn).and_then(|s| s.enabled), Some(true));
    assert_eq!(ui.widget(ids.stop_btn).and_then(|s| s.enabled), Some(false));
    assert_eq!(ui.widget(ids.clear_btn).and_then(|s| s.enabled), Some(true));
}

#[test]
fn test_simulated_execution_thread_flow() {
    let mut runner = JobRunner::new(
        vec![
            Job::new(JobId(1), "step-a", "mock", &[]),
            Job::new(JobId(2), "step-b", "mock", &[]),
            Job::new(JobId(3), "step-c", "mock", &[]),
        ],
        2,
    );

    runner.set_script(
        JobId(1),
        vec![
            ScriptStep::new(10, StreamKind::Stdout, "\x1b[32mJob 1 started\x1b[0m"),
            ScriptStep::new(15, StreamKind::Stdout, "Job 1 finished"),
        ],
        0,
    );
    runner.set_script(
        JobId(2),
        vec![
            ScriptStep::new(10, StreamKind::Stderr, "\x1b[33mJob 2 warning\x1b[0m"),
            ScriptStep::new(15, StreamKind::Stdout, "Job 2 finished"),
        ],
        0,
    );
    runner.set_script(
        JobId(3),
        vec![ScriptStep::new(10, StreamKind::Stdout, "Job 3 finished")],
        0,
    );

    runner.start_all(None);

    let deadline = Instant::now() + Duration::from_secs(5);
    while runner.is_running || runner.active_count() > 0 {
        runner.drain_messages(None);
        assert!(Instant::now() < deadline, "simulated execution timed out");
        thread::sleep(Duration::from_millis(5));
    }

    assert_eq!(runner.succeeded_count(), 3);
    assert_eq!(runner.failed_count(), 0);
    assert_eq!(runner.pending_count(), 0);

    let job1 = runner.find_job(JobId(1)).unwrap();
    assert_eq!(job1.status, JobStatus::Succeeded);
    assert_eq!(job1.log_buffer.len(), 2);
    assert_eq!(job1.log_buffer[0].text, "Job 1 started");
    assert_eq!(job1.log_buffer[1].text, "Job 1 finished");

    let job2 = runner.find_job(JobId(2)).unwrap();
    assert_eq!(job2.status, JobStatus::Succeeded);
    assert_eq!(job2.log_buffer[0].text, "Job 2 warning");
    assert_eq!(job2.log_buffer[0].stream, StreamKind::Stderr);
}

fn main() -> GuiResult<()> {
    println!("Starting mock_job_runner headless walkthrough...");

    let mut ui = Ui::new(MockBackend::default());
    let mut runner = JobRunner::new(default_demo_jobs(), 2);
    for (id, (steps, code)) in default_simulated_scripts() {
        runner.set_script(id, steps, code);
    }

    let ids = build_job_runner_ui(&mut ui, &runner)?;
    ui.show(ids.window)?;
    assert_eq!(ui.backend().shown, vec![ids.window]);

    // Check initial state
    assert_eq!(runner.pending_count(), 6);
    assert_eq!(runner.active_count(), 0);
    assert_eq!(runner.concurrency_limit, 2);

    // Start execution with bounded concurrency
    runner.start_all(None);
    refresh_job_runner_ui(&mut ui, &ids, &runner)?;

    assert_eq!(runner.active_count(), 2);
    assert_eq!(runner.pending_count(), 4);

    let deadline = Instant::now() + Duration::from_secs(5);
    while runner.is_running || runner.active_count() > 0 {
        runner.drain_messages(None);
        refresh_job_runner_ui(&mut ui, &ids, &runner)?;
        assert!(Instant::now() < deadline, "mock_job_runner run timed out");
        thread::sleep(Duration::from_millis(10));
    }

    refresh_job_runner_ui(&mut ui, &ids, &runner)?;

    assert_eq!(runner.succeeded_count(), 6);
    assert_eq!(runner.failed_count(), 0);
    assert_eq!(runner.pending_count(), 0);
    assert_eq!(runner.active_count(), 0);

    // Select each job and verify logs
    for idx in 0..6 {
        runner.select(idx);
        refresh_job_runner_ui(&mut ui, &ids, &runner)?;
        let selected = runner.selected_job().unwrap();
        assert_eq!(selected.status, JobStatus::Succeeded);
        assert!(!selected.log_buffer.is_empty());
        assert!(selected.elapsed() > Duration::ZERO);
    }

    println!(
        "mock_job_runner PASS — verified bounded concurrency, status pills, elapsed timers, ANSI parsing, and headless Mock UI with {} widgets",
        ui.widget_count()
    );

    Ok(())
}

#[test]
fn test_job_runner_paired_menu_bar_and_shortcuts() -> GuiResult<()> {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);
    let runner = JobRunner::new(default_demo_jobs(), 2);
    let ids = build_job_runner_ui(&mut ui, &runner)?;

    // Menu bar attached and contains submenus
    assert!(
        ui.backend().menus.len() >= 3,
        "menu bar and submenus attached"
    );

    // Paired shortcuts match documented commands
    assert_eq!(
        ui.backend()
            .menu_shortcuts
            .get(&ids.menu.mi_new_job)
            .map(String::as_str),
        Some("Ctrl+N")
    );
    assert_eq!(
        ui.backend()
            .menu_shortcuts
            .get(&ids.menu.mi_save_job)
            .map(String::as_str),
        Some("Ctrl+S")
    );
    assert_eq!(
        ui.backend()
            .menu_shortcuts
            .get(&ids.menu.mi_exit)
            .map(String::as_str),
        Some("Ctrl+Q")
    );
    assert_eq!(
        ui.backend()
            .menu_shortcuts
            .get(&ids.menu.mi_run)
            .map(String::as_str),
        Some("F5")
    );
    assert_eq!(
        ui.backend()
            .menu_shortcuts
            .get(&ids.menu.mi_stop)
            .map(String::as_str),
        Some("Esc")
    );

    Ok(())
}

#[test]
fn test_seeded_jobs_are_labeled_simulated_and_user_jobs_run_real() {
    let mut runner = JobRunner::new(default_demo_jobs(), 2);
    // 1. Verify all seeded jobs are flagged as simulated and rows carry the label
    for job in &runner.jobs {
        assert!(
            job.is_simulated,
            "seeded job {} must be marked simulated",
            job.name
        );
        assert!(
            job.display_row().contains("[simulated]"),
            "seeded row must display [simulated]: {}",
            job.display_row()
        );
    }

    // 2. Verify seeded job full_log_text starts with [simulated] marker
    let seeded_job = &mut runner.jobs[0];
    seeded_job.append_log(StreamKind::Stdout, "Simulated cargo check output line");
    let log_text = seeded_job.full_log_text();
    assert!(
        log_text.starts_with("[simulated]"),
        "seeded job full_log_text must start with [simulated] marker: {log_text}"
    );

    // 3. Add a real user-configured job
    let user_job_id = runner
        .add_job("real-user-job", "cargo", "--version")
        .expect("add user job");
    let user_job = runner.find_job(user_job_id).expect("user job exists");
    assert!(
        !user_job.is_simulated,
        "user-added job must not be marked simulated"
    );
    assert!(
        !user_job.display_row().contains("[simulated]"),
        "user-added job row must not contain [simulated]: {}",
        user_job.display_row()
    );

    // 4. Run the user job in the runner and verify it runs for real (spawns real subprocess)
    runner.start_all(None);
    let deadline = Instant::now() + Duration::from_secs(5);
    while runner.is_running || runner.active_count() > 0 {
        runner.drain_messages(None);
        assert!(Instant::now() < deadline, "user job execution timed out");
        thread::sleep(Duration::from_millis(5));
    }

    let finished_user_job = runner.find_job(user_job_id).expect("user job exists");
    assert_eq!(finished_user_job.status, JobStatus::Succeeded);
    assert_eq!(finished_user_job.exit_code, Some(0));
    let real_log = finished_user_job.full_log_text();
    assert!(
        !real_log.starts_with("[simulated]"),
        "real job log must not start with [simulated] marker"
    );
    assert!(
        real_log.contains("cargo"),
        "real job log must contain real cargo output: {real_log}"
    );
}

#[test]
fn test_status_bar_identifies_simulated_seeded_jobs() {
    let mut ui = Ui::new(MockBackend::default());
    let runner = JobRunner::new(default_demo_jobs(), 2);
    let ids = build_job_runner_ui(&mut ui, &runner).expect("build UI");

    let status_text = ui
        .widget(ids.status_label)
        .and_then(|spec| spec.text.clone())
        .unwrap_or_default();
    assert!(
        status_text.contains("Seeded jobs are simulated; add a job to run a real command"),
        "status bar must warn about simulated seeded jobs: {status_text}"
    );
}

#[test]
fn test_editing_seeded_job_converts_it_to_real_job() {
    let mut runner = JobRunner::new(default_demo_jobs(), 2);
    runner.select(0);
    assert!(runner.selected_job().unwrap().is_simulated);

    runner
        .update_selected_job("custom-cargo", "cargo", "--version")
        .expect("update job");
    let updated = runner.selected_job().unwrap();
    assert!(!updated.is_simulated);
    assert!(!updated.display_row().contains("[simulated]"));
}
