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
use native_gui_rs::{TaskEvent, Ui, UiEvent, WidgetKind};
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

    let intro = ui
        .create(
            WidgetKind::Label,
            Some("A worker streams the child's output through UiProxy; the UI thread drains the lines."),
        )
        .expect("intro label should be created");
    ui.attach(window, intro).expect("attach intro");
    ui.set_position(intro, 16, 12).expect("position intro");
    ui.set_size(intro, 648, 24).expect("size intro");

    let command_label = ui
        .create(WidgetKind::Label, Some("Command:"))
        .expect("command label should be created");
    ui.attach(window, command_label)
        .expect("attach command label");
    ui.set_position(command_label, 16, 48)
        .expect("position command label");
    ui.set_size(command_label, 80, 24)
        .expect("size command label");

    let command_input = ui
        .create(WidgetKind::TextInput, None)
        .expect("command input should be created");
    ui.attach(window, command_input)
        .expect("attach command input");
    ui.set_position(command_input, 100, 44)
        .expect("position command input");
    ui.set_size(command_input, 564, 28)
        .expect("size command input");
    ui.set_text(command_input, &command_line)
        .expect("prefill the demo command");

    let start_button = ui
        .create(WidgetKind::Button, Some("Start"))
        .expect("start button should be created");
    ui.attach(window, start_button)
        .expect("attach start button");
    ui.set_position(start_button, 16, 88)
        .expect("position start button");
    ui.set_size(start_button, 140, 32)
        .expect("size start button");

    let cancel_button = ui
        .create(WidgetKind::Button, Some("Cancel"))
        .expect("cancel button should be created");
    ui.attach(window, cancel_button)
        .expect("attach cancel button");
    ui.set_position(cancel_button, 172, 88)
        .expect("position cancel button");
    ui.set_size(cancel_button, 140, 32)
        .expect("size cancel button");
    ui.set_enabled(cancel_button, false)
        .expect("disable cancel button");

    let status = ui
        .create(WidgetKind::Label, Some("idle"))
        .expect("status label should be created");
    ui.attach(window, status).expect("attach status");
    ui.set_position(status, 328, 92).expect("position status");
    ui.set_size(status, 336, 24).expect("size status");

    let output_label = ui
        .create(WidgetKind::Label, Some("Output:"))
        .expect("output label should be created");
    ui.attach(window, output_label)
        .expect("attach output label");
    ui.set_position(output_label, 16, 132)
        .expect("position output label");
    ui.set_size(output_label, 80, 24)
        .expect("size output label");

    let log_widget = ui
        .create(
            WidgetKind::TextArea,
            Some("Press Start to run the command; its output tail appears here."),
        )
        .expect("log should be created");
    ui.attach(window, log_widget).expect("attach log");
    ui.set_position(log_widget, 16, 160).expect("position log");
    ui.set_size(log_widget, 648, 348).expect("size log");

    let targets = ProcessTargets {
        status,
        log: log_widget,
    };
    let mut running: Option<RunningProcess> = None;

    ui.show(window).expect("show window");

    loop {
        let event = match ui.wait_event() {
            Ok(event) => event,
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
