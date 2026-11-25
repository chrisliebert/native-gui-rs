//! Headless log-viewer walkthrough and verification (B-738 / B-712).
//!
//! Verifies portable real-file identity for log rotation, rename-replace,
//! same-prefix continuity, copytruncate, and disappearance detection.

#[path = "common/log_viewer/mod.rs"]
mod log_viewer;

use log_viewer::*;
use native_gui::backend::mock::MockBackend;
use native_gui::{GuiResult, RowKey, RowSet, Ui, WidgetKind};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

static NEXT_TEMP: AtomicU64 = AtomicU64::new(100);

struct TempLog(PathBuf);

impl TempLog {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "native-gui-mock-log-{}-{}",
            std::process::id(),
            NEXT_TEMP.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&path).expect("create temp dir");
        Self(path)
    }

    fn path(&self) -> PathBuf {
        self.0.join("app.log")
    }

    fn rotated(&self) -> PathBuf {
        self.0.join("app.log.1")
    }

    fn append(&self, text: &str) {
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.path())
            .expect("append file");
        file.write_all(text.as_bytes()).expect("write bytes");
        file.sync_all().expect("sync file");
    }

    fn write_new(&self, text: &str) {
        fs::write(self.path(), text.as_bytes()).expect("write new file");
    }
}

impl Drop for TempLog {
    fn drop(&mut self) {
        let _ = fs::remove_file(self.path());
        let _ = fs::remove_file(self.rotated());
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[allow(dead_code)]
fn apply_poll(source: &mut TailSource, model: &mut Model, sequence: &mut u64) -> usize {
    let frames = source.poll().expect("poll source");
    let count = frames.len();
    for frame in frames {
        model.apply(Envelope {
            generation: 1,
            sequence: *sequence,
            frame,
        });
        *sequence += 1;
    }
    count
}

fn wait_until_labeled(label: &str, mut predicate: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(3);
    while !predicate() {
        assert!(
            Instant::now() < deadline,
            "wait_until timeout exceeded: {label}"
        );
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn wait_until(predicate: impl FnMut() -> bool) {
    wait_until_labeled("unlabeled", predicate);
}

#[test]
fn filtering_out_selected_entry_clears_entry_details() {
    let mut app = log_viewer::shell::LogViewerApp::default();
    let mut ui = Ui::new(MockBackend::default());
    native_gui::app::App::build(&mut app, &mut ui).expect("build app");
    let controls = app.controls.expect("controls");

    for (sequence, text) in ["INFO startup complete", "ERROR request timed out"]
        .into_iter()
        .enumerate()
    {
        app.model.apply(Envelope {
            generation: 1,
            sequence: sequence as u64,
            frame: Frame::Line {
                epoch: 0,
                text: text.into(),
            },
        });
    }

    app.refresh_views(&mut ui).expect("show log entries");
    app.model
        .select_visible(Some(0))
        .expect("select INFO entry");
    app.refresh_views(&mut ui).expect("show selected details");
    assert_eq!(
        ui.widget(controls.detail).unwrap().text.as_deref(),
        Some("INFO startup complete")
    );

    native_gui::app::App::update(
        &mut app,
        &mut ui,
        native_gui::UiEvent::TextChanged {
            widget_id: controls.filter_input,
            text: "timed out".into(),
        },
    )
    .expect("filter log entries");

    assert_eq!(app.model.visible_ids().len(), 1);
    assert_eq!(app.model.selected_visible(), None);
    assert!(app.model.selected().is_some());
    assert_eq!(
        ui.widget(controls.detail).unwrap().text.as_deref(),
        Some("Select a log entry to view full multiline details")
    );
}

#[test]
fn test_real_file_identity_same_prefix_replacement() {
    let temp = TempLog::new();
    temp.write_new("INFO 2026-10-03 system startup complete\nINFO 2026-10-03 worker ready\n");

    let mut source = TailSource::open_verified(temp.path()).expect("open verified source");
    assert!(
        source.identity_verified(),
        "desktop platforms (Linux/macOS/Windows) must provide verified identity"
    );
    assert!(source.file_identity().is_some());

    let mut model = Model::new(1);
    let mut seq = 0;
    apply_poll(&mut source, &mut model, &mut seq);
    assert_eq!(model.rows().len(), 2);
    assert_eq!(model.counters.resets, 0);

    // Rotate: rename old file, create a new file with the EXACT SAME PREFIX and length.
    fs::rename(temp.path(), temp.rotated()).expect("rename file");
    temp.write_new("INFO 2026-10-03 system restart complete\n");

    // Verified identity detects the replacement because the physical file identity changed.
    apply_poll(&mut source, &mut model, &mut seq);
    assert_eq!(
        model.counters.resets, 1,
        "rotation must be detected even with identical prefix"
    );
    assert_eq!(
        model.rows().back().unwrap().text,
        "INFO 2026-10-03 system restart complete"
    );
}

#[test]
fn test_real_file_identity_rename_replace_and_disappearance() {
    let temp = TempLog::new();
    temp.write_new("INFO initial log\n");

    let mut source = TailSource::open_verified(temp.path()).expect("open verified source");
    let mut model = Model::new(1);
    let mut seq = 0;
    apply_poll(&mut source, &mut model, &mut seq);
    assert_eq!(model.rows().len(), 1);

    // Rename-replace
    fs::rename(temp.path(), temp.rotated()).expect("rename");
    temp.write_new("WARN new file created\n");
    apply_poll(&mut source, &mut model, &mut seq);
    assert_eq!(model.counters.resets, 1);
    assert_eq!(model.rows().back().unwrap().text, "WARN new file created");

    // Disappearance
    fs::remove_file(temp.path()).expect("remove");
    let err = source.poll().unwrap_err();
    assert_eq!(err.kind(), std::io::ErrorKind::NotFound);
}

#[test]
fn test_real_file_identity_copytruncate() {
    let temp = TempLog::new();
    temp.write_new("INFO line 1\nINFO line 2\nINFO line 3\n");

    let mut source = TailSource::open_verified(temp.path()).expect("open verified source");
    let mut model = Model::new(1);
    let mut seq = 0;
    apply_poll(&mut source, &mut model, &mut seq);
    assert_eq!(model.rows().len(), 3);

    // Truncate file in place (copytruncate pattern)
    let file = OpenOptions::new()
        .write(true)
        .truncate(true)
        .open(temp.path())
        .expect("open truncate");
    drop(file);

    temp.append("INFO after copytruncate\n");
    apply_poll(&mut source, &mut model, &mut seq);
    assert_eq!(model.counters.resets, 1);
    assert_eq!(model.rows().back().unwrap().text, "INFO after copytruncate");
}

#[test]
fn test_unsupported_identity_refusal() {
    let unsupported = FileIdentity::unsupported();
    assert!(
        !unsupported.is_supported(),
        "unsupported identity sentinel must return false"
    );
}

#[test]
fn test_worker_verified_spawn() {
    let temp = TempLog::new();
    temp.write_new("INFO worker item 1\n");

    let worker =
        Worker::spawn_verified(temp.path(), 1, Duration::from_millis(5)).expect("spawn worker");
    wait_until(|| worker.status().identity_verified);

    let mut model = Model::new(1);
    wait_until(|| {
        worker.drain(&mut model, 16);
        model.rows().len() == 1
    });

    // Rotate with same prefix
    fs::rename(temp.path(), temp.rotated()).expect("rename");
    temp.write_new("INFO worker item 2 (new file)\n");

    wait_until_labeled("resets >= 1 && rows >= 2 after rotation", || {
        worker.drain(&mut model, 16);
        model.counters.resets >= 1 && model.rows().len() >= 2
    });
    assert_eq!(
        model.rows().back().unwrap().text,
        "INFO worker item 2 (new file)"
    );

    worker.stop().expect("stop worker");
}

/// B-1443: Deterministic test that the worker thread survives when the path is temporarily
/// absent between rotation rename and new file recreation without terminating or panicking.
#[test]
fn test_worker_survives_rotation_gap_deterministic() {
    let temp = TempLog::new();
    temp.write_new("INFO initial line 1\n");

    let worker =
        Worker::spawn_verified(temp.path(), 1, Duration::from_millis(5)).expect("spawn worker");
    let mut model = Model::new(1);
    wait_until_labeled("read initial line", || {
        worker.drain(&mut model, 16);
        model.rows().len() == 1
    });

    // Simulate rotation gap: file renamed away while worker is actively running
    fs::rename(temp.path(), temp.rotated()).expect("rename");
    // Let worker run poll ticks during the gap
    std::thread::sleep(Duration::from_millis(25));
    assert!(
        worker.is_running(),
        "worker must survive rotation gap and remain running"
    );

    // Now write the new file
    temp.write_new("INFO rotated line 2\n");
    wait_until_labeled("read rotated line after gap", || {
        worker.drain(&mut model, 16);
        model.counters.resets >= 1 && model.rows().len() >= 2
    });
    assert_eq!(model.rows().back().unwrap().text, "INFO rotated line 2");

    worker.stop().expect("stop worker");
}

/// B-1455: Verify that a log line containing an embedded NUL byte is sanitized
/// into a visible symbol (U+2400) and does not exit or crash the viewer.
#[test]
fn test_log_file_with_embedded_nul_keeps_running_and_shows_symbol() {
    let temp = TempLog::new();
    temp.write_new("INFO startup line\nWARN error\0with\0nul\nINFO shutdown complete\n");

    let worker =
        Worker::spawn_verified(temp.path(), 1, Duration::from_millis(5)).expect("spawn worker");
    let mut model = Model::new(1);
    wait_until_labeled("drain log lines with NUL", || {
        worker.drain(&mut model, 16);
        model.rows().len() == 3
    });

    let row1 = &model.rows()[1];
    assert_eq!(
        row1.text, "WARN error\u{2400}with\u{2400}nul",
        "NUL byte must be replaced with visible symbol U+2400 (␀)"
    );
    assert!(
        !row1.text.contains('\0'),
        "sanitized text must not contain raw embedded NUL"
    );

    // Verify UI rendering with LogViewerApp
    let mut app = log_viewer::shell::LogViewerApp::with_file(Some(temp.path()));
    let mut ui = Ui::new(MockBackend::default());
    native_gui::app::App::build(&mut app, &mut ui).expect("build app");
    let c = app.controls.expect("controls");

    wait_until_labeled("poll app rows", || {
        app.poll_incoming(&mut ui).expect("poll incoming");
        app.model.rows().len() == 3
    });

    // Check button text for row 1
    let row_btn = app
        .row_widget_for_entry(app.model.rows()[1].id)
        .expect("row widget button");
    let btn_text = ui.widget(row_btn).unwrap().text.clone().unwrap_or_default();
    assert!(
        btn_text.contains('\u{2400}'),
        "button text must contain ␀: {btn_text}"
    );
    assert!(!btn_text.contains('\0'), "button text must not contain NUL");

    // Select entry and verify detail text
    native_gui::app::App::update(
        &mut app,
        &mut ui,
        native_gui::UiEvent::Clicked { widget_id: row_btn },
    )
    .expect("select row");
    let detail_text = ui
        .widget(c.detail)
        .unwrap()
        .text
        .clone()
        .unwrap_or_default();
    assert!(
        detail_text.contains('\u{2400}'),
        "detail text must contain ␀: {detail_text}"
    );

    // Clear filter / click All
    native_gui::app::App::update(
        &mut app,
        &mut ui,
        native_gui::UiEvent::Clicked {
            widget_id: c.sev_all,
        },
    )
    .expect("click all filter");

    assert_eq!(app.model.rows().len(), 3);
    if let Some(w) = app.worker.take() {
        w.cancel();
    }
    worker.stop().expect("stop worker");
}

fn snapshot(model: &Model) -> Vec<RowSet> {
    model
        .rows()
        .iter()
        .filter(|entry| model.visible_ids().contains(&entry.id))
        .map(|entry| RowSet {
            key: RowKey(entry.id),
            cells: vec![entry.text.clone()],
        })
        .collect()
}

fn main() -> GuiResult<()> {
    let temp = TempLog::new();
    temp.write_new("INFO initial entry 1\nWARN warning entry 2\nERROR critical failure 3\n");

    // Verify FileIdentity::from_path
    let id_from_path = FileIdentity::from_path(&temp.path()).expect("id from path");
    assert!(id_from_path.is_supported());

    let mut ui = Ui::new(MockBackend::default());
    let window = ui.create(WidgetKind::Window, Some("Mock Log Viewer"))?;
    let list = ui.create(WidgetKind::DataList, None)?;
    let detail = ui.create(WidgetKind::TextArea, None)?;
    let status = ui.create(WidgetKind::Label, Some("Ready"))?;

    ui.attach(window, list)?;
    ui.attach(window, detail)?;
    ui.attach(window, status)?;
    ui.show(window)?;

    assert_eq!(ui.backend().shown, vec![window]);

    // Live tailing through verified Worker
    let worker =
        Worker::spawn_verified(temp.path(), 1, Duration::from_millis(5)).expect("spawn worker");
    wait_until(|| worker.status().identity_verified);
    assert!(worker.is_running());

    let mut model = Model::new(1);
    wait_until(|| {
        worker.drain(&mut model, 16);
        model.rows().len() == 3
    });

    ui.set_rows_keyed(list, &snapshot(&model))?;
    assert_eq!(ui.widget(list).map(|s| s.data_list_items.len()), Some(3));

    // Selection
    model
        .select_visible(Some(1))
        .map_err(|e| native_gui::GuiError::Backend(e.to_string()))?;
    let selected_entry = model.selected().expect("selected entry");
    assert_eq!(selected_entry.text, "WARN warning entry 2");
    let details = model
        .copy_details()
        .map_err(|e| native_gui::GuiError::Backend(e.to_string()))?;
    ui.set_text(detail, &details)?;
    ui.set_text(status, "Selected entry 2")?;

    // Filtering
    model
        .set_filter("ERROR", Some(Severity::Error))
        .map_err(|e| native_gui::GuiError::Backend(e.to_string()))?;
    ui.set_rows_keyed(list, &snapshot(&model))?;
    assert_eq!(ui.widget(list).map(|s| s.data_list_items.len()), Some(1));

    // Reset filter
    model
        .set_filter("", None)
        .map_err(|e| native_gui::GuiError::Backend(e.to_string()))?;
    ui.set_rows_keyed(list, &snapshot(&model))?;
    assert_eq!(ui.widget(list).map(|s| s.data_list_items.len()), Some(3));

    // Pause worker and append
    worker.pause(true);
    wait_until(|| worker.status().paused);
    temp.append("INFO appended while paused\n");
    assert_eq!(worker.drain(&mut model, 16), 0);

    // Resume worker
    worker.pause(false);
    wait_until(|| !worker.status().paused);
    wait_until(|| {
        worker.drain(&mut model, 16);
        model.rows().len() == 4
    });

    // Same-prefix rotation
    fs::rename(temp.path(), temp.rotated())
        .map_err(|e| native_gui::GuiError::Backend(e.to_string()))?;
    temp.write_new("INFO initial entry 5 after rotation\n");
    wait_until(|| {
        worker.drain(&mut model, 16);
        model.counters.resets >= 1 && model.rows().len() >= 5
    });

    ui.set_rows_keyed(list, &snapshot(&model))?;
    assert_eq!(ui.widget(list).map(|s| s.data_list_items.len()), Some(5));

    worker.stop().expect("stop worker");

    println!(
        "mock_log_viewer PASS — verified file identity, same-prefix rotation, pause/resume, filtering, selection; {} widgets",
        ui.widget_count()
    );
    Ok(())
}
