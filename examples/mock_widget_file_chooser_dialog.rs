//! Headless walkthrough for the `FileChooserDialog` trigger (default
//! features, CI-runnable).
//!
//! Mirrors `gui_widget_file_chooser_dialog.rs` through the Mock backend: the
//! picker defaults to open-file mode, `PickFolder` is recorded on both sides,
//! the non-chooser guard reports a typed error, and the selection / cancel /
//! close event flow is replayed through the Mock event queue exactly like the
//! native dispatch loop.

use native_gui_rs::backend::mock::MockBackend;
use native_gui_rs::{FileChooserMode, GuiError, Ui, UiEvent, WidgetKind};

struct Harness {
    scenarios: usize,
    failures: usize,
}

impl Harness {
    fn check(&mut self, condition: bool, label: &str) {
        self.scenarios += 1;
        if condition {
            println!("  [pass] {label}");
        } else {
            println!("  [fail] {label}");
            self.failures += 1;
        }
    }
}

fn main() {
    let mut harness = Harness {
        scenarios: 0,
        failures: 0,
    };
    let mut ui = Ui::new(MockBackend::default());

    // 1. Build the same tree as the native example.
    let window = ui
        .create(WidgetKind::Window, Some("FileChooserDialog widget example"))
        .expect("window");
    let container = ui.create(WidgetKind::Container, None).expect("container");
    let file_chooser = ui
        .create(WidgetKind::FileChooserDialog, Some("Choose a file..."))
        .expect("file chooser");
    ui.attach(window, container).expect("attach container");
    ui.attach(container, file_chooser)
        .expect("attach file chooser");
    harness.check(
        ui.widget(file_chooser)
            .map(|spec| spec.kind == WidgetKind::FileChooserDialog)
            == Some(true),
        "file chooser builds inside the window container",
    );

    // 2. The picker defaults to open-file and accepts folder mode.
    harness.check(
        ui.widget(file_chooser).map(|spec| spec.file_chooser_mode)
            == Some(FileChooserMode::OpenFile),
        "the picker defaults to open-file mode",
    );
    ui.set_file_chooser_mode(file_chooser, FileChooserMode::PickFolder)
        .expect("switch to folder picking");
    harness.check(
        ui.widget(file_chooser).map(|spec| spec.file_chooser_mode)
            == Some(FileChooserMode::PickFolder),
        "PickFolder mode is recorded on the shared spec",
    );

    // 3. Non-chooser widgets report a typed error.
    harness.check(
        matches!(
            ui.set_file_chooser_mode(container, FileChooserMode::PickFolder),
            Err(GuiError::UnsupportedWidget("set_file_chooser_mode"))
        ),
        "a container rejects set_file_chooser_mode with UnsupportedWidget",
    );

    // 4. Show the window, then replay the native event flow: pick a file,
    //    cancel once, and close the window.
    ui.show(window).expect("show window");
    harness.check(
        ui.backend().shown == vec![window],
        "show() surfaces the window on the backend",
    );
    ui.backend_mut().push_event(UiEvent::SelectionChanged {
        widget_id: file_chooser,
        selected: Some("/tmp/report.csv".to_owned()),
        index: None,
    });
    ui.backend_mut().push_event(UiEvent::SelectionChanged {
        widget_id: file_chooser,
        selected: None,
        index: None,
    });
    ui.backend_mut()
        .push_event(UiEvent::WindowClosed { widget_id: window });

    let mut seen = Vec::new();
    loop {
        match ui.poll_event() {
            Ok(Some(event)) => seen.push(event),
            Ok(None) => break,
            Err(error) => panic!("dispatch should succeed: {error:?}"),
        }
    }
    harness.check(
        matches!(
            seen.first(),
            Some(UiEvent::SelectionChanged { widget_id, selected: Some(path), .. })
                if *widget_id == file_chooser && path == "/tmp/report.csv"
        ),
        "the chosen file arrives as a SelectionChanged with the path",
    );
    harness.check(
        matches!(
            seen.get(1),
            Some(UiEvent::SelectionChanged { widget_id, selected: None, .. })
                if *widget_id == file_chooser
        ),
        "cancellation arrives as a SelectionChanged with no path",
    );
    harness.check(
        matches!(seen.last(), Some(UiEvent::WindowClosed { widget_id }) if *widget_id == window),
        "the close event still arrives after dialog activity",
    );

    if harness.failures == 0 {
        println!(
            "mock_widget_file_chooser_dialog PASS — {} scenarios, {} event(s) replayed",
            harness.scenarios,
            seen.len()
        );
    } else {
        println!(
            "mock_widget_file_chooser_dialog FAIL — {} of {} scenarios failed",
            harness.failures, harness.scenarios
        );
        std::process::exit(1);
    }
}
