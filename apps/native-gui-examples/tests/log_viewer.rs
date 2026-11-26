#[path = "../examples/common/log_viewer/mod.rs"]
mod log_viewer;

use log_viewer::*;
use native_gui::app::App;
use native_gui::backend::mock::MockBackend;
use native_gui::{Color, IconRole, RowKey, RowSet, Ui, UiEvent, WidgetKind};
use std::fs::{self, OpenOptions};
use std::io::{BufWriter, Seek, SeekFrom, Write};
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
    fs::write(fixture.log(), b"INFO initial\n").unwrap();
    let worker = Worker::spawn(fixture.log(), 1, Duration::from_millis(5)).unwrap();
    let mut model = Model::new(1);
    wait_until(|| {
        worker.drain(&mut model, 16);
        model.rows().len() == 1
    });
    // The open window is seeded first. An unconsumed *live* burst can
    // still overflow the bounded queue, with explicit loss accounting.
    fixture.append("INFO burst\n".repeat(10_000).as_bytes());
    wait_until(|| {
        worker.drain(&mut model, 0);
        model.counters.queue_dropped == 10_000 - QUEUED_FRAMES as u64
    });
    worker.cancel();
    wait_until(|| !worker.is_running());
    let count = worker.drain(&mut model, usize::MAX);
    assert_eq!(count, QUEUED_FRAMES);
    assert_eq!(model.rows().len(), QUEUED_FRAMES + 1);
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
        (controls.reveal_btn, IconRole::Folder),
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

fn write_large(fixture: &Fixture, lines: usize) -> u64 {
    let mut file = BufWriter::new(fs::File::create(fixture.log()).unwrap());
    for index in 0..lines {
        writeln!(file, "INFO large line {index:06} payload abcdefghij").unwrap();
    }
    file.flush().unwrap();
    file.get_ref().metadata().unwrap().len()
}

fn drain_source(source: &mut TailSource, model: &mut Model, sequence: &mut u64) {
    for _ in 0..1_000 {
        let frames = source.poll().unwrap();
        if frames.is_empty() && !source.filling() {
            break;
        }
        for frame in frames {
            model.apply(Envelope {
                generation: 1,
                sequence: *sequence,
                frame,
            });
            *sequence += 1;
        }
        assert!(model.rows().len() <= RING_ENTRIES);
        assert!(source.window().lines <= RING_ENTRIES);
        assert!(source.partial_bytes() <= ENTRY_BYTES);
    }
    assert!(!source.filling(), "window did not finish loading");
}

fn navigate(source: &mut TailSource, model: &mut Model, sequence: &mut u64, nav: Nav) {
    let before = source.bytes_read();
    let frame = source.navigate(nav).unwrap();
    model.apply(Envelope {
        generation: 1,
        sequence: *sequence,
        frame,
    });
    *sequence += 1;
    drain_source(source, model, sequence);
    let read = source.bytes_read() - before;
    eprintln!("{nav:?}: read {read} bytes, window {:?}", source.window());
    assert!(read < 64 * 1024, "{nav:?} read {read} bytes");
}

fn first_text(model: &Model) -> &str {
    &model.rows().front().unwrap().text
}

fn last_text(model: &Model) -> &str {
    &model.rows().back().unwrap().text
}

#[test]
fn large_file_opens_at_tail_and_pages_by_seek() {
    const LINES: usize = 60_000;
    let fixture = Fixture::new();
    let size = write_large(&fixture, LINES);
    let mut source = TailSource::open(fixture.log()).unwrap();
    let mut model = Model::new(1);
    let mut sequence = 0;
    drain_source(&mut source, &mut model, &mut sequence);
    let read = source.bytes_read();
    eprintln!("open: read {read} of {size} bytes");
    assert!(size > 2_000_000);
    assert!(read * 50 < size, "open read {read} of {size}");
    assert_eq!(model.rows().len(), RING_ENTRIES);
    assert_eq!(
        last_text(&model),
        format!("INFO large line {:06} payload abcdefghij", LINES - 1)
    );
    assert_eq!(
        first_text(&model),
        format!(
            "INFO large line {:06} payload abcdefghij",
            LINES - RING_ENTRIES
        )
    );
    let window = source.window();
    assert!(window.following);
    assert_eq!((window.file_len, window.end), (size, size));

    navigate(&mut source, &mut model, &mut sequence, Nav::Start);
    assert_eq!(
        first_text(&model),
        "INFO large line 000000 payload abcdefghij"
    );
    assert_eq!(model.rows().len(), RING_ENTRIES);
    assert!(!source.window().following);
    assert_eq!(source.window().start, 0);

    navigate(&mut source, &mut model, &mut sequence, Nav::Newer);
    assert!(first_text(&model).contains(&format!("{RING_ENTRIES:06}")));
    navigate(&mut source, &mut model, &mut sequence, Nav::Newer);
    navigate(&mut source, &mut model, &mut sequence, Nav::Older);
    assert!(first_text(&model).contains(&format!("{RING_ENTRIES:06}")));
    assert!(last_text(&model).contains(&format!("{:06}", 2 * RING_ENTRIES - 1)));
    navigate(&mut source, &mut model, &mut sequence, Nav::Older);
    assert_eq!(
        first_text(&model),
        "INFO large line 000000 payload abcdefghij"
    );

    // Browse windows do not grow on append; following picks appends up again.
    fixture.append(b"WARN appended after open\n");
    drain_source(&mut source, &mut model, &mut sequence);
    assert!(!last_text(&model).contains("appended"));
    navigate(&mut source, &mut model, &mut sequence, Nav::FollowTail);
    assert_eq!(last_text(&model), "WARN appended after open");
    fixture.append(b"ERROR live append\n");
    drain_source(&mut source, &mut model, &mut sequence);
    assert_eq!(last_text(&model), "ERROR live append");
    assert!(
        source.bytes_read() * 10 < size,
        "total {}",
        source.bytes_read()
    );

    // Truncate/rewrite: Reset and re-seed from the new tail.
    let before = source.bytes_read();
    let new_size = write_large(&fixture, 20_000);
    drain_source(&mut source, &mut model, &mut sequence);
    assert_eq!(model.counters.resets, 1);
    assert_eq!(
        last_text(&model),
        "INFO large line 019999 payload abcdefghij"
    );
    assert!(model.rows().len() <= RING_ENTRIES);
    assert!((source.bytes_read() - before) * 20 < new_size);
}

#[test]
fn worker_navigates_large_file_while_paused() {
    let fixture = Fixture::new();
    write_large(&fixture, 20_000);
    let worker = Worker::spawn(fixture.log(), 1, Duration::from_millis(5)).unwrap();
    let mut model = Model::new(1);
    wait_until(|| {
        worker.drain(&mut model, 128);
        model
            .rows()
            .back()
            .is_some_and(|e| e.text.contains("019999"))
    });
    worker.pause(true);
    worker.navigate(Nav::Start);
    wait_until(|| {
        worker.drain(&mut model, 128);
        model.rows().len() == RING_ENTRIES && model.rows()[0].text.contains("000000")
    });
    assert!(!worker.status().window.following);
    assert!(worker.status().bytes_read < 200_000);
}

#[test]
fn short_pages_and_navigation_boundaries_do_not_overlap_or_disappear() {
    let fixture = Fixture::new();
    write_large(&fixture, 300);
    let mut source = TailSource::open(fixture.log()).unwrap();
    let mut model = Model::new(1);
    let mut sequence = 0;
    drain_source(&mut source, &mut model, &mut sequence);
    assert!(first_text(&model).contains("000044"));
    navigate(&mut source, &mut model, &mut sequence, Nav::Older);
    assert_eq!(model.rows().len(), 44);
    assert!(first_text(&model).contains("000000"));
    assert!(last_text(&model).contains("000043"));
    navigate(&mut source, &mut model, &mut sequence, Nav::Newer);
    assert_eq!(model.rows().len(), RING_ENTRIES);
    assert!(first_text(&model).contains("000044"));
    // At EOF, Newer keeps the page rather than blanking the display.
    navigate(&mut source, &mut model, &mut sequence, Nav::Newer);
    assert!(first_text(&model).contains("000044"));
    assert!(last_text(&model).contains("000299"));
    navigate(&mut source, &mut model, &mut sequence, Nav::Start);
    navigate(&mut source, &mut model, &mut sequence, Nav::Older);
    assert_eq!(model.rows().len(), RING_ENTRIES);
    assert!(first_text(&model).contains("000000"));
}

#[test]
fn sparse_four_gib_file_reads_only_its_tail_window() {
    let fixture = Fixture::new();
    let tail = 4 * 1024 * 1024 * 1024u64;
    {
        let mut file = fs::File::create(fixture.log()).unwrap();
        file.seek(SeekFrom::Start(tail)).unwrap();
        file.write_all(b"\n").unwrap();
        for index in 0..RING_ENTRIES {
            writeln!(file, "INFO sparse {index:06}").unwrap();
        }
    }
    let mut source = TailSource::open(fixture.log()).unwrap();
    let mut model = Model::new(1);
    let mut sequence = 0;
    drain_source(&mut source, &mut model, &mut sequence);
    assert_eq!(model.rows().len(), RING_ENTRIES);
    assert_eq!(first_text(&model), "INFO sparse 000000");
    assert_eq!(last_text(&model), "INFO sparse 000255");
    assert_eq!(source.window().start, tail + 1);
    assert!(source.bytes_read() < 32 * 1024);
}

#[test]
fn unterminated_utf8_suffix_preserves_all_complete_tail_lines() {
    let fixture = Fixture::new();
    write_large(&fixture, 600);
    fixture.append(b"INFO caf\xc3");
    let mut source = TailSource::open(fixture.log()).unwrap();
    let mut model = Model::new(1);
    let mut sequence = 0;
    drain_source(&mut source, &mut model, &mut sequence);
    assert_eq!(model.rows().len(), RING_ENTRIES);
    assert!(first_text(&model).contains("000344"));
    assert!(last_text(&model).contains("000599"));
    assert_eq!(source.partial_bytes(), 9);
    fixture.append(b"\xa9\n");
    drain_source(&mut source, &mut model, &mut sequence);
    assert_eq!(last_text(&model), "INFO café");
    assert_eq!(source.window().lines, RING_ENTRIES);
}

#[test]
fn oversized_unterminated_suffix_does_not_hide_preceding_tail_lines() {
    let fixture = Fixture::new();
    write_large(&fixture, 300);
    // More than the former backward-scan cap: scanning must still find
    // the last complete lines, with only one scan chunk held at a time.
    fixture.append(&vec![b'x'; ENTRY_BYTES * (RING_ENTRIES + 2)]);
    let mut source = TailSource::open(fixture.log()).unwrap();
    let mut model = Model::new(1);
    let mut sequence = 0;
    drain_source(&mut source, &mut model, &mut sequence);
    assert_eq!(model.rows().len(), RING_ENTRIES);
    assert!(first_text(&model).contains("000044"));
    assert!(last_text(&model).contains("000299"));
    assert_eq!(source.partial_bytes(), ENTRY_BYTES);
    fixture.append(b"\nINFO recovered\n");
    drain_source(&mut source, &mut model, &mut sequence);
    assert_eq!(model.counters.rejected_lines, 1);
    assert_eq!(last_text(&model), "INFO recovered");
}

#[test]
fn rotation_and_truncation_while_browsing_reseed_large_tail() {
    let fixture = Fixture::new();
    write_large(&fixture, 20_000);
    let mut source = TailSource::open_verified(fixture.log()).unwrap();
    let mut model = Model::new(1);
    let mut sequence = 0;
    drain_source(&mut source, &mut model, &mut sequence);
    navigate(&mut source, &mut model, &mut sequence, Nav::Start);
    fs::rename(fixture.log(), fixture.0.join("rotated.log")).unwrap();
    write_large(&fixture, 10_000);
    let before = source.bytes_read();
    drain_source(&mut source, &mut model, &mut sequence);
    assert_eq!(model.counters.resets, 1);
    assert!(last_text(&model).contains("009999"));
    assert!(source.window().following);
    assert!(source.bytes_read() - before < 64 * 1024);
    navigate(&mut source, &mut model, &mut sequence, Nav::Start);
    // Same inode and prefix, shorter than the known file but still beyond
    // the browsed offset: this must reset too.
    write_large(&fixture, 5_000);
    let before = source.bytes_read();
    drain_source(&mut source, &mut model, &mut sequence);
    assert_eq!(model.counters.resets, 2);
    assert!(last_text(&model).contains("004999"));
    assert!(source.bytes_read() - before < 64 * 1024);
}

#[test]
fn worker_backpressure_preserves_windows_and_cancels_when_queue_full() {
    let fixture = Fixture::new();
    write_large(&fixture, 1_000);
    let worker = Worker::spawn(fixture.log(), 1, Duration::from_millis(5)).unwrap();
    let mut model = Model::new(1);
    // Let the worker fill the queue without a consumer; then drain slowly.
    wait_until(|| worker.status().window.lines > QUEUED_FRAMES);
    // A new navigation request interrupts a blocked old window. Its clear
    // marker must survive the full queue so old tail rows cannot leak in.
    worker.navigate(Nav::Start);
    wait_until(|| worker.status().window.start == 0);
    wait_until(|| {
        worker.drain(&mut model, 7);
        model.rows().len() == RING_ENTRIES && first_text(&model).contains("000000")
    });
    assert!(last_text(&model).contains("000255"));
    assert_eq!(model.counters.queue_dropped, 0);
    worker.pause(true);
    wait_until(|| worker.status().paused);
    worker.navigate(Nav::FollowTail);
    wait_until(|| worker.status().window.following);
    // Cancellation must interrupt backpressure even with no further drain.
    let start = Instant::now();
    worker.stop().unwrap();
    assert!(start.elapsed() < Duration::from_secs(3));
}

#[test]
fn shell_navigation_buttons_load_pages_and_tail_resumes_following() {
    let fixture = Fixture::new();
    write_large(&fixture, 1_000);
    let mut ui = Ui::new(MockBackend::default());
    let mut app = log_viewer::shell::LogViewerApp::with_file(Some(fixture.log()));
    App::build(&mut app, &mut ui).unwrap();
    let c = app.controls.unwrap();
    wait_until(|| {
        app.poll_incoming(&mut ui).unwrap();
        app.model.rows().len() == RING_ENTRIES
    });
    // Every loaded row (not just the first 25) is reachable in the scroll area.
    let last_id = app.model.rows().back().unwrap().id;
    assert!(app.row_widget_for_entry(last_id).is_some());
    App::update(
        &mut app,
        &mut ui,
        UiEvent::Clicked {
            widget_id: c.pause_btn,
        },
    )
    .unwrap();
    for (button, first, last) in [
        (c.start_btn, "000000", "000255"),
        (c.newer_btn, "000256", "000511"),
        (c.older_btn, "000000", "000255"),
    ] {
        App::update(&mut app, &mut ui, UiEvent::Clicked { widget_id: button }).unwrap();
        wait_until(|| {
            app.poll_incoming(&mut ui).unwrap();
            app.model.rows().len() == RING_ENTRIES
                && first_text(&app.model).contains(first)
                && last_text(&app.model).contains(last)
        });
        assert!(!app.following_tail);
    }
    App::update(
        &mut app,
        &mut ui,
        UiEvent::Clicked {
            widget_id: c.tail_btn,
        },
    )
    .unwrap();
    wait_until(|| {
        app.poll_incoming(&mut ui).unwrap();
        app.model.rows().len() == RING_ENTRIES && last_text(&app.model).contains("000999")
    });
    assert!(!app.paused);
    assert!(app.following_tail);
    fixture.append(b"WARN live again\n");
    wait_until(|| {
        app.poll_incoming(&mut ui).unwrap();
        last_text(&app.model) == "WARN live again"
    });
    let status = ui.widget(c.status).unwrap().text.as_deref().unwrap();
    assert!(status.contains("following tail"));
    assert!(status.contains("filter applies to loaded window"));
}

/// B-1455: Embedded NUL bytes and C0 control characters in log lines must be replaced
/// with visible symbols (U+2400 block) at ingestion, and per-row UI set_text errors must
/// be handled gracefully without crashing or terminating the app.
#[test]
fn log_with_embedded_nul_and_c0_controls_sanitized_without_exit() {
    let fixture = Fixture::new();
    std::fs::write(
        fixture.log(),
        b"INFO line 1 startup\nERROR line 2 with\x00embedded\x00nul and \x01soh\x7fdel\nINFO line 3 recovery\n",
    )
    .unwrap();
    let mut ui = Ui::new(MockBackend::default());
    let mut app = log_viewer::shell::LogViewerApp::with_file(Some(fixture.log()));
    App::build(&mut app, &mut ui).unwrap();
    let c = app.controls.unwrap();

    wait_until(|| {
        app.poll_incoming(&mut ui).unwrap();
        app.model.rows().len() == 3
    });

    let row1 = &app.model.rows()[1];
    assert_eq!(
        row1.text,
        "ERROR line 2 with\u{2400}embedded\u{2400}nul and \u{2401}soh\u{2421}del"
    );
    assert!(!row1.text.contains('\0'));

    let second_row_btn = app.row_widget_for_entry(row1.id).unwrap();
    let btn_text = ui.widget(second_row_btn).unwrap().text.as_deref().unwrap();
    assert!(btn_text.contains('\u{2400}'));
    assert!(!btn_text.contains('\0'));

    // Clear filter / click All
    App::update(
        &mut app,
        &mut ui,
        UiEvent::Clicked {
            widget_id: c.sev_all,
        },
    )
    .unwrap();

    let status = ui.widget(c.status).unwrap().text.as_deref().unwrap();
    assert!(status.contains("3 entries"));
    assert!(!status.contains("could not be displayed"));

    // Direct apply of unsanitized Frame::Line to Model also sanitizes
    let mut direct_model = Model::new(1);
    direct_model.apply(Envelope {
        generation: 1,
        sequence: 0,
        frame: Frame::Line {
            epoch: 0,
            text: "WARN direct\0apply".into(),
        },
    });
    assert_eq!(direct_model.rows()[0].text, "WARN direct\u{2400}apply");
}

/// B-1478: Verify that multi-gigabyte files (e.g. 4 GiB+ sparse file) are indexed
/// with memory-bounded chunk-windowed indexing and followed asynchronously in live-tail
/// mode without reading the full file or exhausting memory.
#[test]
fn b1478_multigigabyte_chunk_windowed_indexing_and_async_live_tail() {
    let fixture = Fixture::new();
    {
        let mut file = fs::File::create(fixture.log()).unwrap();
        let sparse_offset = 4 * 1024 * 1024 * 1024u64; // 4 GiB
        file.seek(SeekFrom::Start(sparse_offset)).unwrap();
        file.write_all(b"\n").unwrap();
        for index in 0..1000 {
            writeln!(file, "INFO sparse gigabyte log entry {index:06}").unwrap();
        }
        file.sync_all().unwrap();
    }

    let mut ui = Ui::new(MockBackend::default());
    let mut app = log_viewer::shell::LogViewerApp::with_file(Some(fixture.log()));
    App::build(&mut app, &mut ui).unwrap();
    let c = app.controls.unwrap();

    // 1. Initial open must position at tail window (entries 744..999) without slurping 4 GiB
    wait_until(|| {
        app.poll_incoming(&mut ui).unwrap();
        app.model.rows().len() == RING_ENTRIES && last_text(&app.model).contains("000999")
    });
    assert!(first_text(&app.model).contains("000744"));
    assert!(app.following_tail);

    // Verify worker bytes read is memory bounded (< 64 KiB vs 4 GiB file)
    let bytes_read = app
        .worker
        .as_ref()
        .map(|w| w.status().bytes_read)
        .unwrap_or(0);
    assert!(
        bytes_read < 64 * 1024,
        "bytes read during 4 GiB open must be under 64 KiB: {bytes_read}"
    );

    // Status bar summarizes file size (> 4 GiB) and following mode
    let status_str = ui.widget(c.status).unwrap().text.as_deref().unwrap();
    assert!(status_str.contains("following tail"));
    assert!(status_str.contains("42949")); // part of 4 GiB byte count

    // 2. Chunk-windowed navigation: Older button pages backward by 256 lines
    App::update(
        &mut app,
        &mut ui,
        UiEvent::Clicked {
            widget_id: c.older_btn,
        },
    )
    .unwrap();
    wait_until(|| {
        app.poll_incoming(&mut ui).unwrap();
        app.model.rows().len() == RING_ENTRIES && last_text(&app.model).contains("000743")
    });
    assert!(first_text(&app.model).contains("000488"));
    assert!(!app.following_tail);

    // 3. Chunk-windowed navigation: Newer button pages forward
    App::update(
        &mut app,
        &mut ui,
        UiEvent::Clicked {
            widget_id: c.newer_btn,
        },
    )
    .unwrap();
    wait_until(|| {
        app.poll_incoming(&mut ui).unwrap();
        app.model.rows().len() == RING_ENTRIES && last_text(&app.model).contains("000999")
    });
    assert!(first_text(&app.model).contains("000744"));

    // 4. Return to Tail mode (resumes live following)
    App::update(
        &mut app,
        &mut ui,
        UiEvent::Clicked {
            widget_id: c.tail_btn,
        },
    )
    .unwrap();
    wait_until(|| {
        app.poll_incoming(&mut ui).unwrap();
        app.following_tail
    });

    // 5. Asynchronous live-tail follow mode: append new lines to the 4 GiB file
    {
        let mut append_file = OpenOptions::new().append(true).open(fixture.log()).unwrap();
        writeln!(append_file, "WARN live appended entry 001000").unwrap();
        append_file.sync_all().unwrap();
    }

    wait_until(|| {
        app.poll_incoming(&mut ui).unwrap();
        last_text(&app.model).contains("001000")
    });
    assert_eq!(last_text(&app.model), "WARN live appended entry 001000");

    let final_bytes_read = app
        .worker
        .as_ref()
        .map(|w| w.status().bytes_read)
        .unwrap_or(0);
    assert!(
        final_bytes_read < 256 * 1024,
        "total bytes read for multi-gigabyte operations must remain under 256 KiB: {final_bytes_read}"
    );

    if let Some(worker) = app.worker.take() {
        worker.cancel();
    }
}
