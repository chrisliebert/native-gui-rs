#[path = "../examples/common/log_viewer/mod.rs"]
mod log_viewer;

use log_viewer::*;
use native_gui::app::App;
use native_gui::backend::mock::MockBackend;
use native_gui::{Color, IconRole, RowKey, RowSet, Ui, UiEvent, WidgetKind};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

static NEXT_TEMP: AtomicU64 = AtomicU64::new(0);

struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "native-gui-log-viewer-{}-{}",
            std::process::id(),
            NEXT_TEMP.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
    fn log(&self) -> PathBuf {
        self.0.join("source.log")
    }
    fn append(&self, bytes: &[u8]) {
        let mut file = OpenOptions::new().append(true).open(self.log()).unwrap();
        file.write_all(bytes).unwrap();
        file.sync_all().unwrap();
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        for name in ["source.log", "rotated.log"] {
            let path = self.0.join(name);
            if path.exists() {
                fs::remove_file(path).unwrap();
            }
        }
        fs::remove_dir(&self.0).unwrap();
    }
}

fn line(sequence: u64, text: &str) -> Envelope {
    Envelope {
        generation: 1,
        sequence,
        frame: Frame::Line {
            epoch: 0,
            text: text.into(),
        },
    }
}

fn apply_poll(source: &mut TailSource, model: &mut Model, sequence: &mut u64) -> usize {
    let frames = source.poll().unwrap();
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

#[test]
fn real_append_partial_utf8_multiline_and_filter() {
    let fixture = Fixture::new();
    fs::write(
        fixture.log(),
        b"ERROR failure\r\n stack trace\nINFO caf\xc3",
    )
    .unwrap();
    let mut source = TailSource::open(fixture.log()).unwrap();
    assert!(!source.identity_verified());
    let mut model = Model::new(1);
    let mut sequence = 0;
    assert_eq!(apply_poll(&mut source, &mut model, &mut sequence), 2);
    assert_eq!(model.rows()[0].text, "ERROR failure\n stack trace");
    assert_eq!(source.partial_bytes(), 9);
    fixture.append(b"\xa9\nWARN warning\n");
    apply_poll(&mut source, &mut model, &mut sequence);
    assert_eq!(model.rows()[1].text, "INFO café");
    model.select_visible(Some(0)).unwrap();
    let selected = model.selected().unwrap().id;
    model.set_filter("warning", Some(Severity::Warn)).unwrap();
    assert_eq!(model.visible_ids(), &[model.rows()[2].id]);
    assert_eq!(model.selected().unwrap().id, selected);
    assert_eq!(model.copy_details().unwrap(), "ERROR failure\n stack trace");
    model.set_filter("[.*]", None).unwrap();
    assert!(
        model.visible_ids().is_empty(),
        "filter is literal, not regex"
    );
    assert!(model
        .set_filter(&"x".repeat(FILTER_BYTES + 1), None)
        .is_err());
    fixture.append(b"\xff\n");
    apply_poll(&mut source, &mut model, &mut sequence);
    assert_eq!(model.counters.rejected_lines, 1);
    assert_eq!(model.notice.as_deref(), Some("Invalid UTF-8 physical line"));
}

#[test]
fn real_rotation_truncation_disappearance_and_reopen() {
    let fixture = Fixture::new();
    fs::write(fixture.log(), b"INFO original\nunfinished").unwrap();
    let mut source = TailSource::open(fixture.log()).unwrap();
    let mut model = Model::new(1);
    let mut sequence = 0;
    apply_poll(&mut source, &mut model, &mut sequence);
    fs::rename(fixture.log(), fixture.0.join("rotated.log")).unwrap();
    fs::write(fixture.log(), b"WARN replacement with a longer prefix\n").unwrap();
    apply_poll(&mut source, &mut model, &mut sequence);
    assert_eq!(model.counters.resets, 1);
    assert_eq!(model.counters.discarded_partial_bytes, 10);
    assert_eq!(
        model.rows()[1].text,
        "WARN replacement with a longer prefix"
    );
    fs::write(fixture.log(), b"ERROR short\n").unwrap();
    apply_poll(&mut source, &mut model, &mut sequence);
    assert_eq!(model.counters.resets, 2);
    assert_eq!(model.rows()[2].text, "ERROR short");
    fs::remove_file(fixture.log()).unwrap();
    assert_eq!(
        source.poll().unwrap_err().kind(),
        std::io::ErrorKind::NotFound
    );
    fs::write(fixture.log(), b"INFO reopened\n").unwrap();
    let mut reopened = TailSource::open(fixture.log()).unwrap();
    assert_eq!(reopened.poll().unwrap().len(), 1);
}

#[test]
fn burst_ring_cache_and_partial_line_are_bounded() {
    let mut model = Model::new(1);
    for sequence in 0..10_000 {
        model.apply(line(sequence, &format!("INFO entry {sequence}")));
    }
    assert_eq!(model.rows().len(), RING_ENTRIES);
    assert_eq!(model.visible_ids().len(), RING_ENTRIES);
    assert_eq!(model.counters.evicted, 10_000 - RING_ENTRIES as u64);
    assert!(model.retained_text_bytes() <= RING_ENTRIES * ENTRY_BYTES);
    assert_eq!(model.rows().back().unwrap().id, 10_000);
    model.select_visible(Some(0)).unwrap();
    model.apply(line(10_000, "INFO evict selected"));
    assert!(model.selected().is_none());
    assert!(model.notice.as_ref().unwrap().contains("evicted"));

    let fixture = Fixture::new();
    fs::write(fixture.log(), vec![b'x'; ENTRY_BYTES * 3]).unwrap();
    let mut source = TailSource::open(fixture.log()).unwrap();
    for _ in 0..3 {
        assert!(source.poll().unwrap().is_empty());
        assert!(source.partial_bytes() <= ENTRY_BYTES);
    }
    fixture.append(b"\nINFO recovered\n");
    let frames = source.poll().unwrap();
    assert!(matches!(frames[0], Frame::Rejected { .. }));
    assert!(matches!(&frames[1], Frame::Line { text, .. } if text == "INFO recovered"));
}

#[test]
fn generations_gaps_and_oversized_continuations_do_not_fake_complete_entries() {
    let mut model = Model::new(1);
    model.apply(line(0, "ERROR initial"));
    model.apply(line(2, " lost predecessor"));
    assert_eq!(model.rows().len(), 2);
    assert!(model.rows()[1].incomplete);
    assert!(
        model.rows()[0].incomplete,
        "gap may have lost a continuation"
    );
    model.select_visible(Some(1)).unwrap();
    assert!(model.copy_details().unwrap().starts_with("[INCOMPLETE"));
    model.apply(line(3, &format!(" {}", "x".repeat(ENTRY_BYTES - 1))));
    assert_eq!(model.counters.oversized_continuations, 1);
    assert!(model.retained_text_bytes() <= RING_ENTRIES * ENTRY_BYTES);
    assert!(model.change_source(1).is_err());
    model.change_source(2).unwrap();
    model.apply(line(4, "INFO stale"));
    assert_eq!(model.counters.stale, 1);
    assert!(model.rows().is_empty());
    model.apply(Envelope {
        generation: 2,
        sequence: 0,
        frame: Frame::Line {
            epoch: 0,
            text: "INFO new".into(),
        },
    });
    assert_eq!(model.rows()[0].id, 3, "IDs are not reused across sources");
}

fn wait_until(mut predicate: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(3);
    while !predicate() {
        assert!(Instant::now() < deadline, "worker deadline exceeded");
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[test]
fn real_worker_append_pause_resume_cancel_and_error() {
    let fixture = Fixture::new();
    fs::write(fixture.log(), b"INFO start\n").unwrap();
    let worker = Worker::spawn(fixture.log(), 1, Duration::from_millis(5)).unwrap();
    let mut model = Model::new(1);
    wait_until(|| {
        worker.drain(&mut model, 16);
        model.rows().len() == 1
    });
    worker.pause(true);
    wait_until(|| worker.status().paused);
    assert!(!worker.status().identity_verified);
    fixture.append(b"WARN appended\n");
    assert_eq!(worker.drain(&mut model, 16), 0);
    assert_eq!(model.rows().len(), 1);
    worker.pause(false);
    wait_until(|| {
        worker.drain(&mut model, 16);
        model.rows().len() == 2
    });
    assert!(worker.is_running());
    worker.pause(true);
    wait_until(|| worker.status().paused);
    worker.cancel();
    wait_until(|| !worker.is_running());
    assert!(worker.status().finished);
    assert!(worker.status().error.is_none());
    worker.stop().unwrap();
    let failed = Worker::spawn(fixture.0.join("missing"), 2, Duration::from_millis(5)).unwrap();
    wait_until(|| !failed.is_running());
    assert!(failed.status().error.is_some());
    failed.stop().unwrap();
    assert!(TailSource::open(&fixture.0).is_err(), "directory refused");
    assert!(Worker::spawn(fixture.log(), 3, Duration::ZERO).is_err());
}

#[test]
fn old_worker_envelopes_cannot_mutate_new_source_generation() {
    let fixture = Fixture::new();
    fs::write(fixture.log(), b"INFO old\n").unwrap();
    let worker = Worker::spawn(fixture.log(), 1, Duration::from_millis(5)).unwrap();
    worker.pause(true);
    wait_until(|| worker.status().paused);
    worker.pause(false);
    let mut old_model = Model::new(1);
    wait_until(|| {
        worker.drain(&mut old_model, 1);
        old_model.rows().len() == 1
    });
    fixture.append(b"INFO queued old generation\n");
    let deadline = Instant::now() + Duration::from_secs(3);
    let mut new_model = Model::new(2);
    while new_model.counters.stale == 0 {
        worker.drain(&mut new_model, 16);
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(new_model.rows().is_empty());
    worker.stop().unwrap();
}

#[test]
fn cancellation_wakes_idle_wait_and_drop_joins_worker() {
    let fixture = Fixture::new();
    fs::write(fixture.log(), b"").unwrap();
    let worker = Worker::spawn(fixture.log(), 1, Duration::from_secs(60)).unwrap();
    worker.pause(true);
    wait_until(|| worker.status().paused);
    let start = Instant::now();
    worker.stop().unwrap();
    assert!(start.elapsed() < Duration::from_secs(3));
    let worker = Worker::spawn(fixture.log(), 2, Duration::from_millis(5)).unwrap();
    drop(worker);
    // Fixture cleanup immediately removes the source; no detached tail remains.
}

#[test]
fn real_worker_10000_burst_has_bounded_queue_with_explicit_losses() {
    let fixture = Fixture::new();
    let bytes = "INFO burst\n".repeat(10_000);
    fs::write(fixture.log(), bytes).unwrap();
    let worker = Worker::spawn(fixture.log(), 1, Duration::from_millis(5)).unwrap();
    let mut model = Model::new(1);
    wait_until(|| {
        worker.drain(&mut model, 0);
        model.counters.queue_dropped == 10_000 - QUEUED_FRAMES as u64
    });
    worker.cancel();
    wait_until(|| !worker.is_running());
    let count = worker.drain(&mut model, usize::MAX);
    assert_eq!(count, QUEUED_FRAMES);
    assert_eq!(model.rows().len(), QUEUED_FRAMES);
    assert!(model.retained_text_bytes() <= RING_ENTRIES * ENTRY_BYTES);
    assert_eq!(worker.drain(&mut model, 1), 0);
    worker.stop().unwrap();
}

#[test]
fn shell_uses_stock_icons_and_color_codes_log_rows() {
    let mut ui = Ui::new(MockBackend::default());
    let mut app = log_viewer::shell::LogViewerApp::default();
    App::build(&mut app, &mut ui).unwrap();
    let controls = app.controls.unwrap();

    for (widget, role) in [
        (controls.file_chooser, IconRole::Open),
        (controls.pause_btn, IconRole::Stop),
        (controls.sev_all, IconRole::ListBulleted),
        (controls.sev_info, IconRole::Information),
        (controls.sev_warn, IconRole::Warning),
        (controls.sev_error, IconRole::Error),
        (controls.copy_btn, IconRole::Copy),
    ] {
        assert_eq!(ui.widget(widget).and_then(|spec| spec.icon), Some(role));
    }
    assert_eq!(
        ui.widget(controls.filter_input)
            .and_then(|spec| spec.placeholder_text.as_deref()),
        Some("Filter log messages...")
    );

    app.model
        .apply(line(0, "[INFO] Cluster manager initialized"));
    app.model
        .apply(line(1, "[WARN] Retry limit nearly reached"));
    app.model.apply(line(
        2,
        "[ERROR] Cluster manager unavailable\n  connection refused",
    ));
    app.refresh_views(&mut ui).unwrap();
    let rows: Vec<_> = ui
        .backend()
        .created
        .values()
        .filter(|spec| {
            spec.kind == WidgetKind::Button
                && spec
                    .parent
                    .and_then(|parent| ui.widget(parent))
                    .is_some_and(|parent| parent.parent == Some(controls.rows))
        })
        .collect();
    assert_eq!(rows.len(), 3);
    let row_for = |severity: &str| {
        rows.iter()
            .find(|spec| {
                spec.text
                    .as_deref()
                    .is_some_and(|text| text.contains(severity))
            })
            .copied()
            .unwrap()
    };
    let info = row_for("[INFO]");
    assert_eq!(
        info.text.as_deref(),
        Some("#0001  [INFO]  Cluster manager initialized")
    );
    let indicator_for = |severity: &str| {
        ui.backend()
            .created
            .values()
            .find(|spec| spec.text.as_deref() == Some(severity))
            .and_then(|spec| spec.background_color)
            .unwrap()
    };
    assert_eq!(indicator_for("[INFO] severity"), Color::rgb(226, 239, 255));
    assert_eq!(indicator_for("[WARN] severity"), Color::rgb(255, 244, 199));
    let error = row_for("[ERROR]");
    assert_eq!(indicator_for("[ERROR] severity"), Color::rgb(255, 224, 224));
    let error_id = error.id;

    App::update(
        &mut app,
        &mut ui,
        UiEvent::Clicked {
            widget_id: error_id,
        },
    )
    .unwrap();
    assert_eq!(
        ui.widget(controls.detail)
            .and_then(|spec| spec.text.as_deref()),
        Some("[ERROR] Cluster manager unavailable\n  connection refused")
    );

    App::update(
        &mut app,
        &mut ui,
        UiEvent::Clicked {
            widget_id: controls.pause_btn,
        },
    )
    .unwrap();
    assert_eq!(
        ui.widget(controls.pause_btn).and_then(|spec| spec.icon),
        Some(IconRole::Play)
    );
    assert_eq!(
        ui.widget(controls.pause_btn)
            .and_then(|spec| spec.text.as_deref()),
        Some("Resume")
    );
}

#[test]
fn mock_selection_events_keyed_snapshots_and_clipboard_details() {
    let mut ui = Ui::new(MockBackend::default());
    let window = ui
        .create(WidgetKind::Window, Some("Log foundation test"))
        .unwrap();
    let list = ui.create(WidgetKind::DataList, None).unwrap();
    let detail = ui.create(WidgetKind::TextArea, None).unwrap();
    ui.attach(window, list).unwrap();
    ui.attach(window, detail).unwrap();
    ui.show(window).unwrap();
    let mut model = Model::new(1);
    model.apply(line(0, "ERROR duplicate"));
    model.apply(line(1, "ERROR duplicate"));
    let snapshot = |model: &Model| -> Vec<RowSet> {
        model
            .rows()
            .iter()
            .filter(|entry| model.visible_ids().contains(&entry.id))
            .map(|entry| RowSet {
                key: RowKey(entry.id),
                cells: vec![entry.text.clone()],
            })
            .collect()
    };
    ui.set_rows_keyed(list, &snapshot(&model)).unwrap();
    let event = UiEvent::SelectionChanged {
        widget_id: list,
        selected: Some("ERROR duplicate".into()),
        index: Some(1),
    };
    if let UiEvent::SelectionChanged {
        widget_id, index, ..
    } = event
    {
        assert_eq!(widget_id, list);
        model.select_visible(index).unwrap();
        ui.set_selected_index(list, index.unwrap()).unwrap();
    }
    let selected = model.selected().unwrap().id;
    model.apply(line(2, "INFO arrived"));
    ui.set_rows_keyed(list, &snapshot(&model)).unwrap();
    assert_eq!(ui.selected_row_key(list), Some(RowKey(selected)));
    model.set_filter("INFO", None).unwrap();
    ui.set_rows_keyed(list, &snapshot(&model)).unwrap();
    assert_eq!(
        ui.selected_row_key(list),
        None,
        "hidden native selection clears"
    );
    assert_eq!(
        model.selected().unwrap().id,
        selected,
        "inspection selection is retained"
    );
    ui.set_text(detail, &model.copy_details().unwrap()).unwrap();
    ui.copy_to_clipboard(detail).unwrap();
    assert_eq!(ui.backend().clipboard.as_deref(), Some("ERROR duplicate"));
}
