//! Headless walkthrough for the folder-watcher example pair (ASYNC-004).
//!
//! Runs the real pump thread (source → debouncer → `UiProxy`) against
//! scripted sources and asserts classification, debouncing, pause/resume,
//! teardown, and the snapshot classifier over a real scratch folder.

#[path = "common/folder_watcher_core.rs"]
mod folder_watcher_core;

use folder_watcher_core::{
    snapshot_folder, spawn_pump, Debouncer, LiveRow, ScriptedSource, SnapshotSource, WatchCounters,
    WatchEvent, WatchKind, WatcherSource, LIVE_ROWS,
};
use native_gui::backend::mock::MockBackend;
use native_gui::{Ui, WidgetKind};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

fn text_of(ui: &Ui<MockBackend>, widget: native_gui::WidgetId) -> String {
    ui.widget(widget)
        .and_then(|spec| spec.text.clone())
        .unwrap_or_default()
}

fn main() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let _window = ui
        .create(WidgetKind::Window, Some("Folder Watcher"))
        .expect("window");
    let log = ui
        .create(WidgetKind::TextArea, None)
        .expect("live log should be created");
    let status = ui
        .create(WidgetKind::Label, Some("starting"))
        .expect("status label");
    let proxy = ui.task_proxy();

    let mut scenarios = 0;

    // 1. The pump streams classified, debounced rows through `UiProxy`.
    scenarios += 1;
    let paused = Arc::new(AtomicBool::new(false));
    let source = ScriptedSource::events(&[
        ("a.txt", WatchKind::Added),
        ("a.txt", WatchKind::Modified),
        ("b.txt", WatchKind::Added),
        ("b.txt", WatchKind::Removed),
        ("c.txt", WatchKind::Added),
    ]);
    let handle = spawn_pump(Box::new(source), proxy.clone(), log, status, paused.clone());
    handle.join();
    ui.drain_task_commands();
    let rendered = text_of(&ui, log);
    assert!(rendered.contains("added    a.txt  (x2)"), "{rendered}");
    assert!(rendered.contains("added    c.txt"), "{rendered}");
    assert!(
        !rendered.contains("b.txt"),
        "added+removed cancels: {rendered}"
    );
    let status_text = text_of(&ui, status);
    assert!(status_text.starts_with("Stopped"), "{status_text}");
    assert!(status_text.contains("4 change(s)"), "{status_text}");
    assert!(status_text.contains("2 coalesced"), "{status_text}");
    assert!(status_text.contains("1 cancelled"), "{status_text}");

    // 2. Pausing drops events (counted, never rendered).
    scenarios += 1;
    paused.store(true, Ordering::SeqCst);
    let handle = spawn_pump(
        Box::new(ScriptedSource::events(&[("paused.txt", WatchKind::Added)])),
        proxy.clone(),
        log,
        status,
        paused.clone(),
    );
    handle.join();
    ui.drain_task_commands();
    assert!(
        !text_of(&ui, log).contains("paused.txt"),
        "paused events stay out of the log"
    );
    let status_text = text_of(&ui, status);
    // The scripted pump finished, so the state word is `Stopped`; the paused
    // counter still proves the event was dropped, not rendered.
    assert!(status_text.starts_with("Stopped"), "{status_text}");
    assert!(status_text.contains("1 paused"), "{status_text}");

    // 3. Resuming streams again.
    scenarios += 1;
    paused.store(false, Ordering::SeqCst);
    let handle = spawn_pump(
        Box::new(ScriptedSource::events(&[("resumed.txt", WatchKind::Added)])),
        proxy.clone(),
        log,
        status,
        paused.clone(),
    );
    handle.join();
    ui.drain_task_commands();
    assert!(text_of(&ui, log).contains("resumed.txt"));

    // 4. Teardown rejects late events as stale.
    scenarios += 1;
    let mut debouncer = Debouncer::new(400, LIVE_ROWS);
    debouncer.stop();
    assert_eq!(
        debouncer.observe("arrived-after-close.txt", WatchKind::Added, 0),
        folder_watcher_core::ObserveOutcome::Stale
    );
    assert_eq!(debouncer.counters().stale, 1);

    // 5. The snapshot classifier over a real scratch folder.
    scenarios += 1;
    let root = std::env::temp_dir().join("native-gui-folder-watcher-walkthrough");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("scratch folder");
    std::fs::write(root.join("one.txt"), b"one").expect("seed file");
    let first = snapshot_folder(&root);
    assert!(first.contains_key("one.txt"));
    std::fs::write(root.join("two.txt"), b"two").expect("new file");
    let second = snapshot_folder(&root);
    let mut events = SnapshotSource::classify(&first, &second);
    assert_eq!(events, vec![WatchEvent::new("two.txt", WatchKind::Added)]);
    std::fs::write(root.join("one.txt"), b"one plus more").expect("modify file");
    let third = snapshot_folder(&root);
    events = SnapshotSource::classify(&second, &third);
    assert_eq!(
        events,
        vec![WatchEvent::new("one.txt", WatchKind::Modified)]
    );
    std::fs::remove_file(root.join("two.txt")).expect("remove file");
    let fourth = snapshot_folder(&root);
    events = SnapshotSource::classify(&third, &fourth);
    assert_eq!(events, vec![WatchEvent::new("two.txt", WatchKind::Removed)]);
    let _ = std::fs::remove_dir_all(&root);

    // 6. A live snapshot source reports pre-existing files as added.
    scenarios += 1;
    let root = std::env::temp_dir().join("native-gui-folder-watcher-walkthrough-source");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("scratch folder");
    std::fs::write(root.join("seen.txt"), b"seen").expect("seed file");
    let mut source = SnapshotSource::new(root.clone(), std::time::Duration::from_millis(50));
    let event = source.next_event().expect("first poll reports the seed");
    assert_eq!(event, WatchEvent::new("seen.txt", WatchKind::Added));
    let _ = std::fs::remove_dir_all(&root);

    // 7. The debouncer cap keeps the newest rows.
    scenarios += 1;
    let rows: Vec<LiveRow> = {
        let mut debouncer = Debouncer::new(1, LIVE_ROWS);
        for index in 0..LIVE_ROWS + 3 {
            debouncer.observe(
                &format!("row-{index}.txt"),
                WatchKind::Added,
                index as u64 * 10,
            );
        }
        debouncer.rows().to_vec()
    };
    assert_eq!(rows.len(), LIVE_ROWS);
    assert_eq!(rows.last().map(|row| row.path.as_str()), Some("row-14.txt"));

    // 8. Counters partition every raw event: `accepted` already includes the
    //    coalesced subset, so the parts add up to the total seen.
    scenarios += 1;
    let counters = WatchCounters {
        accepted: 3,
        coalesced: 1,
        cancelled: 1,
        paused: 1,
        stale: 1,
    };
    assert_eq!(counters.total(), 6);

    ui.show(_window).expect("window should be shown");
    println!(
        "mock_folder_watcher PASS — {scenarios} scenarios, {} widgets, {} live rows",
        ui.widget_count(),
        text_of(&ui, log).lines().count()
    );
}
