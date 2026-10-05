//! Native process-monitor demo: spawn a child with `std::process` and stream
//! its stdout/stderr lines through a `UiProxy` without ever touching `Ui` on
//! the worker thread.
//!
//! Edit the command line (the demo prints a few lines over about two
//! seconds), press Start, and watch the capped log tail plus the
//! running/exited/cancelled status. Cancel kills the child cooperatively at
//! the next poll boundary.
//!
//! The shared model lives in `examples/common/process_monitor.rs`; the
//! headless counterpart is `examples/mock_process_monitor.rs`.

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
))]
#[path = "common/process_monitor.rs"]
mod process_monitor;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
))]
#[path = "common/platform_backend.rs"]
mod platform_backend;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
))]
use nrg::{Color, ContainerDirection, TaskEvent, Ui, UiEvent, WidgetKind};
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
))]
use process_monitor::{
    demo_command_line, shell_command, ProcessPlan, ProcessTargets, RunningProcess,
};

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
))]
fn main() {
    let backend =
        platform_backend::make_backend("NativeGuiRsProcessMonitor").expect("create backend");
    let mut ui = Ui::new(backend);

    let proxy = ui.task_proxy();
    let mut command_line = demo_command_line().to_owned();

    let window = ui
        .create(WidgetKind::Window, Some("Process monitor"))
        .expect("window should be created");
    ui.set_size(window, 680, 540).expect("size window");

    let root = ui
        .create(WidgetKind::Container, None)
        .expect("root container should be created");
    ui.set_container_direction(root, ContainerDirection::Vertical)
        .expect("root direction");
    ui.set_container_padding(root, 16).expect("root padding");
    ui.set_container_gap(root, 10).expect("root gap");
    ui.attach(window, root).expect("attach root");

    let intro = ui
        .create(
            WidgetKind::Label,
            Some("A worker streams the child's output through UiProxy; the UI thread drains the lines."),
        )
        .expect("intro label should be created");
    ui.attach(root, intro).expect("attach intro");
    ui.set_min_size(intro, 0, 24).expect("intro minimum");

    let command_row = ui
        .create(WidgetKind::Container, None)
        .expect("command row should be created");
    ui.set_container_direction(command_row, ContainerDirection::Horizontal)
        .expect("command row direction");
    ui.set_container_gap(command_row, 8)
        .expect("command row gap");
    ui.attach(root, command_row).expect("attach command row");

    let command_label = ui
        .create(WidgetKind::Label, Some("Command:"))
        .expect("command label should be created");
    ui.attach(command_row, command_label)
        .expect("attach command label");
    ui.set_size(command_label, 80, 24)
        .expect("size command label");

    let command_input = ui
        .create(WidgetKind::TextInput, None)
        .expect("command input should be created");
    ui.attach(command_row, command_input)
        .expect("attach command input");
    ui.set_min_size(command_input, 360, 28)
        .expect("command input minimum");
    ui.set_flex_grow(command_input, 1.0)
        .expect("command input grow");
    ui.set_text(command_input, &command_line)
        .expect("prefill the demo command");

    let controls_row = ui
        .create(WidgetKind::Container, None)
        .expect("controls row should be created");
    ui.set_container_direction(controls_row, ContainerDirection::Horizontal)
        .expect("controls row direction");
    ui.set_container_gap(controls_row, 12)
        .expect("controls row gap");
    ui.attach(root, controls_row).expect("attach controls row");

    let start_button = ui
        .create(WidgetKind::Button, Some("Start"))
        .expect("start button should be created");
    ui.attach(controls_row, start_button)
        .expect("attach start button");
    ui.set_size(start_button, 140, 32)
        .expect("size start button");

    let cancel_button = ui
        .create(WidgetKind::Button, Some("Cancel"))
        .expect("cancel button should be created");
    ui.attach(controls_row, cancel_button)
        .expect("attach cancel button");
    ui.set_size(cancel_button, 140, 32)
        .expect("size cancel button");
    ui.set_enabled(cancel_button, false)
        .expect("disable cancel button");

    let status = ui
        .create(WidgetKind::Label, Some("idle"))
        .expect("status label should be created");
    ui.attach(controls_row, status).expect("attach status");
    ui.set_min_size(status, 0, 24).expect("status minimum");
    ui.set_flex_grow(status, 1.0).expect("status grow");

    let output_label = ui
        .create(WidgetKind::Label, Some("Output:"))
        .expect("output label should be created");
    ui.attach(root, output_label).expect("attach output label");
    ui.set_min_size(output_label, 0, 24)
        .expect("output label minimum");

    let log_panel = ui
        .create(WidgetKind::Container, None)
        .expect("log panel should be created");
    ui.set_container_direction(log_panel, ContainerDirection::Vertical)
        .expect("log panel direction");
    ui.attach(root, log_panel).expect("attach log panel");
    ui.set_min_size(log_panel, 648, 300)
        .expect("log panel minimum");
    ui.set_flex_grow(log_panel, 1.0).expect("log panel grow");
    ui.set_background_color(log_panel, Color::rgb(0xFF, 0xFF, 0xFF))
        .expect("log panel background");

    let log_widget = ui
        .create(
            WidgetKind::TextArea,
            Some("Press Start to run the command; its output tail appears here."),
        )
        .expect("log should be created");
    ui.attach(log_panel, log_widget).expect("attach log");
    ui.set_min_size(log_widget, 0, 0).expect("log minimum");
    ui.set_flex_grow(log_widget, 1.0).expect("log grow");
    ui.set_background_color(log_widget, Color::rgb(0xFF, 0xFF, 0xFF))
        .expect("log background");
    ui.set_layout_root(window).expect("layout root");

    let targets = ProcessTargets {
        status,
        log: log_widget,
    };
    let mut running: Option<RunningProcess> = None;

    ui.show(window).expect("show window");

    // B-442: a capture/smoke runner can bound this run with
    // NGRS_PROCESS_MONITOR_AUTOCLOSE_MS (or the shared
    // NGRS_EXAMPLE_AUTOCLOSE_MS).
    let autoclose = platform_backend::Autoclose::from_env();
    loop {
        let event = match platform_backend::wait_event_bounded(&mut ui, &autoclose) {
            Ok(Some(event)) => event,
            Ok(None) => {
                autoclose.report();
                break;
            }
            Err(err) => {
                eprintln!("event loop error: {err}");
                break;
            }
        };

        match event {
            UiEvent::WindowClosed { .. } => {
                // Kill and reap the child before exiting so no worker
                // outlives the UI and no process is left running.
                if let Some(process) = running.take() {
                    process.request_cancel();
                    process.join();
                }
                break;
            }
            UiEvent::TextChanged { widget_id, text } if widget_id == command_input => {
                command_line = text;
            }
            UiEvent::Clicked { widget_id } if widget_id == start_button => {
                if running.is_none() {
                    let token = proxy.start_task();
                    let _ = ui.set_enabled(start_button, false);
                    let _ = ui.set_enabled(cancel_button, true);
                    let handle = process_monitor::spawn_run(
                        proxy.clone(),
                        token.clone(),
                        targets,
                        ProcessPlan::Real(shell_command(&command_line)),
                    );
                    running = Some(RunningProcess { token, handle });
                }
            }
            UiEvent::Clicked { widget_id } if widget_id == cancel_button => {
                if let Some(process) = &running {
                    process.request_cancel();
                    let _ = ui.set_enabled(cancel_button, false);
                    let _ = ui.set_text(status, "cancelling…");
                }
            }
            UiEvent::Task(TaskEvent::Finished { task }) => {
                if let Some(process) = running.take() {
                    if process.token.id() == task {
                        process.join();
                        let _ = ui.set_enabled(start_button, true);
                        let _ = ui.set_enabled(cancel_button, false);
                    } else {
                        // Stale completion for an older task: ignore it.
                        running = Some(process);
                    }
                }
            }
            UiEvent::Task(TaskEvent::Failed { task, .. }) => {
                if let Some(process) = running.take() {
                    if process.token.id() == task {
                        process.join();
                        let _ = ui.set_enabled(start_button, true);
                        let _ = ui.set_enabled(cancel_button, false);
                    } else {
                        running = Some(process);
                    }
                }
            }
            _ => {}
        }
    }
}

#[cfg(not(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
)))]
fn main() {
    eprintln!("This example requires a native backend: Linux --features gtk-backend, Windows --features windows-backend, or macOS --features cocoa-backend");
}
