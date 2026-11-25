//! Headless walkthrough of the file manager core (Mock backend + `MockFs`).
//!
//! Runs with default features — no display needed (PRD story GH-033). The
//! walkthrough exercises the `FileManagerModel` state machine against an
//! in-memory file system, then mirrors the widget graph through the Mock
//! backend to prove the UI plumbing compiles and populates headlessly.

use std::path::PathBuf;

use native_gui::backend::mock::MockBackend;
use native_gui::{TaskEvent, Ui, UiEvent, WidgetKind};

#[path = "common/file_manager_core.rs"]
mod file_manager_core;

#[path = "common/file_manager_ops.rs"]
mod file_manager_ops;

use file_manager_core::{DeleteOutcome, FileManagerModel, Fs, MockFs, OpenOutcome};

/// Shared fixture: `/home/test` with Documents, a hidden file, and a file.
fn fixture() -> MockFs {
    let fs = MockFs::new();
    fs.add_dir(std::path::Path::new("/home"))
        .expect("add /home");
    let home = PathBuf::from("/home/test");
    fs.add_dir(&home).expect("add home");
    fs.add_dir(&home.join("Documents")).expect("add Documents");
    fs.add_file(&home.join("Documents").join("notes.txt"), 120)
        .expect("add notes.txt");
    fs.add_file(&home.join("Documents").join("budget.csv"), 4096)
        .expect("add budget.csv");
    fs.add_dir(&home.join("Documents").join("Archive"))
        .expect("add Archive");
    fs.add_file(
        &home.join("Documents").join("Archive").join("old.pdf"),
        1024,
    )
    .expect("add old.pdf");
    fs.add_file(&home.join("alpha.txt"), 30)
        .expect("add alpha.txt");
    fs.add_file(&home.join(".hidden"), 10).expect("add .hidden");
    fs
}

fn main() {
    // The real file system is part of the same core; touch it once so the
    // module is exercised in headless builds too.
    let real = file_manager_core::RealFs::new();
    println!("Real home directory: {}", real.home_dir().display());

    let mut model = FileManagerModel::new(Box::new(fixture()));

    // 1. Initial listing: home folder, hidden entries excluded.
    assert_eq!(model.current_dir(), std::path::Path::new("/home/test"));
    let visible = model.visible_entries();
    assert_eq!(visible.len(), 2);
    assert!(visible.iter().any(|(_, entry)| entry.name == "Documents"));
    assert!(visible.iter().any(|(_, entry)| entry.name == "alpha.txt"));

    // 2. Navigate into Documents; directories sort first.
    let docs = PathBuf::from("/home/test/Documents");
    model
        .navigate_to(docs.clone())
        .expect("navigate to Documents");
    let names: Vec<String> = model
        .entries()
        .iter()
        .map(|entry| entry.name.clone())
        .collect();
    assert_eq!(names[0], "Archive");
    assert!(names.contains(&"budget.csv".to_string()));
    assert!(names.contains(&"notes.txt".to_string()));

    // 3. Open a file with the default app (dispatched, not launched).
    let idx = model
        .entries()
        .iter()
        .position(|entry| entry.name == "notes.txt")
        .unwrap();
    model.select(vec![idx]);
    match model.open_selected().expect("open notes.txt") {
        OpenOutcome::Launched(path) => assert_eq!(path, docs.join("notes.txt")),
        other => panic!("unexpected outcome: {other:?}"),
    }

    // 4. New folder, rename, delete to trash.
    model.new_folder("Invoices").expect("new folder");
    let idx = model
        .entries()
        .iter()
        .position(|entry| entry.name == "Invoices")
        .unwrap();
    model.select(vec![idx]);
    model.rename_selected("Invoices-2026").expect("rename");
    match model.delete_selected().expect("delete to trash") {
        DeleteOutcome::Trashed => {}
        other => panic!("expected Trashed, got {other:?}"),
    }
    model.refresh().expect("refresh after trash");
    assert!(!model
        .entries()
        .iter()
        .any(|entry| entry.name == "Invoices-2026"));

    // 5. Copy a file into the parent folder.
    let idx = model
        .entries()
        .iter()
        .position(|entry| entry.name == "budget.csv")
        .unwrap();
    model.select(vec![idx]);
    model.copy_selected().expect("copy");
    model.up().expect("up to home");
    model.paste(false, &mut |_, _| {}).expect("paste");
    assert!(model
        .entries()
        .iter()
        .any(|entry| entry.name == "budget.csv"));

    // 6. Filter narrows the listing.
    model.set_filter("bud".to_string());
    assert_eq!(model.visible_entries().len(), 1);
    model.set_filter(String::new());

    // 7. Show hidden reveals the dotfile; toggling back hides it again.
    model.set_show_hidden(true);
    assert!(model
        .visible_entries()
        .iter()
        .any(|(_, entry)| entry.name == ".hidden"));
    model.set_show_hidden(false);
    assert!(model
        .visible_entries()
        .iter()
        .all(|(_, entry)| entry.name != ".hidden"));

    // 8. Cut + paste moves a file (it must not remain in the source folder).
    let idx = model
        .entries()
        .iter()
        .position(|entry| entry.name == "budget.csv")
        .expect("budget.csv in home");
    model.select(vec![idx]);
    model.cut_selected().expect("cut");
    let archive = PathBuf::from("/home/test/Documents/Archive");
    model.navigate_to(archive.clone()).expect("into Archive");
    model.paste(false, &mut |_, _| {}).expect("paste move");
    assert!(model
        .entries()
        .iter()
        .any(|entry| entry.name == "budget.csv"));
    model.up().expect("up to Documents");
    model.up().expect("up to home");
    assert!(!model
        .entries()
        .iter()
        .any(|entry| entry.name == "budget.csv"));

    // 9. Back/forward history navigation.
    model.navigate_to(docs.clone()).expect("into Documents");
    model.back().expect("back to home");
    assert_eq!(model.current_dir(), std::path::Path::new("/home/test"));
    model.forward().expect("forward to Documents");
    assert_eq!(model.current_dir(), docs.as_path());
    model.up().expect("back up to home");

    // 10. Permanent delete bypasses the trash.
    let temp_fs = file_manager_core::MockFs::new();
    temp_fs
        .add_dir(std::path::Path::new("/home"))
        .expect("add /home");
    temp_fs
        .add_dir(std::path::Path::new("/home/test"))
        .expect("add /home/test");
    temp_fs
        .add_file(std::path::Path::new("/home/test/temp.txt"), 64)
        .expect("add temp.txt");
    let mut temp_model = FileManagerModel::new(Box::new(temp_fs));
    temp_model
        .navigate_to(PathBuf::from("/home/test"))
        .expect("navigate");
    let idx = temp_model
        .entries()
        .iter()
        .position(|entry| entry.name == "temp.txt")
        .expect("temp.txt listed");
    temp_model.select(vec![idx]);
    match temp_model
        .delete_selected_permanently()
        .expect("permanent delete")
    {
        DeleteOutcome::PermanentlyDeleted => {}
        other => panic!("expected PermanentlyDeleted, got {other:?}"),
    }
    assert!(!temp_model
        .entries()
        .iter()
        .any(|entry| entry.name == "temp.txt"));

    // 11. Multi-select reports the combined size in the status text.
    let visible_indices: Vec<usize> = model
        .visible_entries()
        .iter()
        .map(|(index, _)| *index)
        .collect();
    model.select(visible_indices);
    assert!(model.selection_size() > 0);
    assert!(model.status_text().contains("2 selected"));
    model.select(Vec::new());

    // 12. Operations on an empty selection fail cleanly.
    assert!(model.copy_selected().is_err());
    assert!(model.delete_selected().is_err());

    // 13. Drag-and-drop move: a grid row drops onto a folder row (the same
    // `move_paths_to` path the native shell runs on `UiEvent::Dropped`).
    let documents = PathBuf::from("/home/test/Documents");
    model
        .navigate_to(documents.clone())
        .expect("into Documents");
    let (dragged_name, dragged_path) = {
        let visible = model.visible_entries();
        let (_, entry) = visible
            .iter()
            .find(|(_, entry)| entry.name == "notes.txt")
            .expect("notes.txt row");
        (entry.name.clone(), entry.path.clone())
    };
    let archive = documents.join("Archive");
    model
        .move_paths_to(&archive, &[dragged_path], &mut |_, _| {})
        .expect("drag move");
    model.navigate_to(archive).expect("into Archive");
    assert!(model
        .entries()
        .iter()
        .any(|entry| entry.name == dragged_name));
    model.up().expect("up to Documents");
    assert!(!model
        .entries()
        .iter()
        .any(|entry| entry.name == dragged_name));
    model.up().expect("up to home");

    // 7. Mirror the widget graph through the Mock backend (headless UI proof).
    let mut ui = Ui::new(MockBackend::default());
    let window = ui
        .create(WidgetKind::Window, Some("File Manager (Mock)"))
        .expect("window");
    let container = ui.create(WidgetKind::Container, None).expect("container");
    let grid = ui.create(WidgetKind::DataGrid, None).expect("grid");
    let status = ui.create(WidgetKind::Label, Some("")).expect("status");
    ui.attach(window, container).expect("attach container");
    ui.attach(container, grid).expect("attach grid");
    ui.attach(container, status).expect("attach status");
    let rows: Vec<Vec<String>> = model
        .visible_entries()
        .iter()
        .map(|(_, entry)| {
            vec![
                entry.name.clone(),
                file_manager_core::human_size(entry.size),
            ]
        })
        .collect();
    ui.set_data_grid_rows(grid, &rows).expect("populate grid");
    ui.set_text(status, &model.status_text())
        .expect("status text");
    // Sprint-3 wiring: context menu + row drag, all on the Mock backend.
    let ctx = ui.create_menu().expect("context menu");
    let _ = ui.add_menu_item(ctx, "Open").expect("context item");
    ui.attach_context_menu(grid, ctx)
        .expect("attach context menu");
    assert_eq!(ui.backend().context_menus.get(&grid), Some(&ctx));
    ui.set_row_drag(grid, true, true).expect("enable row drag");
    assert!(ui.widget(grid).unwrap().row_drag_source);
    assert!(ui.widget(grid).unwrap().row_drop_target);
    ui.show(window).expect("show window");

    // 14. Async transfer pipeline (FS-313): a worker copies on its own
    // thread and posts progress/finish through the task pipeline, exactly
    // like the native shell's paste handler (B-487).
    let tmp = std::env::temp_dir().join(format!("native-gui-fs313-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(tmp.join("src")).expect("create src");
    std::fs::create_dir_all(tmp.join("dst")).expect("create dst");
    std::fs::write(
        tmp.join("src").join("payload.bin"),
        vec![0x5Au8; 512 * 1024],
    )
    .expect("write payload");
    let bar = ui
        .create(WidgetKind::ProgressBar, None)
        .expect("progress bar");
    ui.attach(container, bar).expect("attach progress bar");

    let proxy = ui.task_proxy();
    let token = proxy.start_task();
    let worker_proxy = proxy.clone();
    let worker_token = token.clone();
    let src_dir = tmp.join("src");
    let dst_dir = tmp.join("dst");
    let (tx, rx) = std::sync::mpsc::channel();
    let worker_src = src_dir.clone();
    let worker_dst = dst_dir.clone();
    let worker = std::thread::spawn(move || {
        let fs = file_manager_core::RealFs::new();
        let sources = vec![worker_src.join("payload.bin")];
        let mut last = -1i32;
        let result = file_manager_core::paste_into(
            &fs,
            &worker_dst,
            &file_manager_core::ClipboardMode::Copy,
            &sources,
            false,
            &|| worker_token.is_cancelled(),
            &mut |done, total| {
                let percent = (done * 100)
                    .checked_div(total)
                    .map_or(100, |value| value.min(100)) as i32;
                if percent != last {
                    last = percent;
                    let _ = worker_proxy.progress(&worker_token, f64::from(percent));
                    let _ = worker_proxy.set_value(bar, percent);
                }
            },
        );
        let _ = tx.send(result);
        if let Err(err) =
            worker_proxy.finish_lossless(&worker_token, std::time::Duration::from_secs(5))
        {
            eprintln!("mock paste worker failed to post completion: {err:?}");
        }
    });
    let mut percents: Vec<f64> = Vec::new();
    let mut finished = false;
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
    while !finished && std::time::Instant::now() < deadline {
        match ui.poll_event().expect("poll") {
            Some(UiEvent::Task(TaskEvent::Progress { task, value })) if task == token.id() => {
                percents.push(value);
            }
            Some(UiEvent::Task(TaskEvent::Finished { task })) if task == token.id() => {
                finished = true;
            }
            Some(_) => {}
            None => std::thread::sleep(std::time::Duration::from_millis(2)),
        }
    }
    worker.join().expect("worker joins");
    assert!(finished, "worker reports finish through the pipeline");
    let outcome = rx
        .try_recv()
        .expect("worker sends its outcome")
        .expect("copy succeeds");
    assert_eq!(
        outcome,
        file_manager_core::TransferOutcome {
            completed: 1,
            cancelled: false,
        }
    );
    assert!(
        percents.windows(2).all(|pair| pair[0] <= pair[1]),
        "progress is monotonic: {percents:?}"
    );
    assert_eq!(percents.last().copied(), Some(100.0));
    assert_eq!(ui.widget(bar).and_then(|spec| spec.value), Some(100));
    assert!(dst_dir.join("payload.bin").exists());

    // 15. A cancelled token stops the transfer before any bytes are written:
    // the outcome reports cancellation and no partial target remains.
    let token = proxy.start_task();
    token.cancel();
    let worker_proxy = proxy.clone();
    let worker_token = token.clone();
    let src_dir = tmp.join("src");
    let dst_dir = tmp.join("dst");
    let (tx, rx) = std::sync::mpsc::channel();
    let worker_src = src_dir.clone();
    let worker_dst = dst_dir.clone();
    let worker = std::thread::spawn(move || {
        let fs = file_manager_core::RealFs::new();
        let sources = vec![worker_src.join("payload.bin")];
        let result = file_manager_core::paste_into(
            &fs,
            &worker_dst,
            &file_manager_core::ClipboardMode::Copy,
            &sources,
            true,
            &|| worker_token.is_cancelled(),
            &mut |_, _| {},
        );
        let _ = tx.send(result);
        if let Err(err) =
            worker_proxy.finish_lossless(&worker_token, std::time::Duration::from_secs(5))
        {
            eprintln!("mock cancel worker failed to post completion: {err:?}");
        }
    });
    let mut finished = false;
    while !finished && std::time::Instant::now() < deadline {
        match ui.poll_event().expect("poll") {
            Some(UiEvent::Task(TaskEvent::Finished { task })) if task == token.id() => {
                finished = true;
            }
            Some(_) => {}
            None => std::thread::sleep(std::time::Duration::from_millis(2)),
        }
    }
    worker.join().expect("worker joins");
    assert!(finished, "cancelled worker still reports finish");
    let outcome = rx
        .try_recv()
        .expect("worker sends its outcome")
        .expect("cancellation is not an error");
    assert!(outcome.cancelled, "token cancellation stops the transfer");
    assert_eq!(outcome.completed, 0);
    assert!(
        src_dir.join("payload.bin").exists(),
        "the source survives cancellation"
    );
    let _ = std::fs::remove_dir_all(&tmp);

    // 16. Search-results view lifecycle (FS-314): each tab owns an explicit
    // results state entered when a search completes and exited when the user
    // returns to browsing; its rows address the results, never the browsed
    // folder's listing entries (the FS-310/FS-314 mapping defect).
    let mut tab = file_manager_core::TabState::new(FileManagerModel::new(Box::new(fixture())));
    assert!(!tab.is_searching(), "the view starts in browsing mode");
    let matches = tab.model.search("pdf", &mut |_, _| {}).expect("search");
    tab.begin_search("  PDF ", matches);
    assert!(tab.is_searching());
    {
        let search = tab.search().expect("results view active");
        assert_eq!(search.needle, "pdf", "the needle is normalized");
        assert_eq!(search.len(), 1);
        assert!(search.rows()[0].contains("old.pdf"));
        let result = search.entry_at(0).expect("row 0 is a result").clone();
        assert_eq!(
            result.path,
            PathBuf::from("/home/test/Documents/Archive/old.pdf"),
            "rows address result paths, not listing entries"
        );
    }
    // Opening a file result launches it and keeps the results view.
    match tab.open_search_result(0).expect("launch result") {
        OpenOutcome::Launched(path) => assert!(path.ends_with("old.pdf")),
        other => panic!("expected Launched, got {other:?}"),
    }
    assert!(
        tab.is_searching(),
        "launching a file keeps the results view"
    );
    // Entering a folder result leaves the results view.
    let dirs = tab
        .model
        .search("archive", &mut |_, _| {})
        .expect("search dirs");
    tab.begin_search("archive", dirs);
    assert_eq!(
        tab.open_search_result(0).expect("enter result"),
        OpenOutcome::EnteredDir
    );
    assert!(
        !tab.is_searching(),
        "entering a folder exits the results view"
    );
    assert_eq!(
        tab.model.current_dir(),
        std::path::Path::new("/home/test/Documents/Archive")
    );
    // Refresh and navigation also return to browsing; the close affordance
    // reports whether a view was actually left.
    let matches = tab.model.search("pdf", &mut |_, _| {}).expect("search");
    tab.begin_search("pdf", matches);
    tab.refresh().expect("refresh");
    assert!(!tab.is_searching(), "refresh exits the results view");
    assert!(!tab.leave_search(), "nothing left to close");
    let matches = tab.model.search("pdf", &mut |_, _| {}).expect("search");
    tab.begin_search("pdf", matches);
    tab.navigate_to(PathBuf::from("/home/test"))
        .expect("navigate home");
    assert!(!tab.is_searching(), "navigation exits the results view");

    // 17. Window clipboard across contexts (FS-315): one clipboard serves
    // every tab/pane; stale sources are dropped with a report, and a cut
    // pasted into a different folder lands there.
    let fs = fixture();
    let mut clipboard = file_manager_core::Clipboard {
        mode: file_manager_core::ClipboardMode::Cut,
        sources: vec![
            PathBuf::from("/home/test/Documents/budget.csv"),
            PathBuf::from("/home/test/gone.txt"),
        ],
    };
    assert_eq!(
        clipboard.drop_stale_sources(&fs),
        1,
        "the missing source is reported, not pasted"
    );
    assert_eq!(clipboard.sources.len(), 1);
    let outcome = file_manager_core::paste_into(
        &fs,
        std::path::Path::new("/home/test"),
        &clipboard.mode,
        &clipboard.sources,
        false,
        &|| false,
        &mut |_, _| {},
    )
    .expect("cross-context paste");
    assert_eq!(outcome.completed, 1);
    assert!(fs.exists(&PathBuf::from("/home/test/budget.csv")));
    assert!(
        !fs.exists(&PathBuf::from("/home/test/Documents/budget.csv")),
        "the cut source left its original context"
    );
    assert_eq!(
        clipboard.sources.len(),
        1,
        "the clipboard survives navigation/tab switches until the shell clears it"
    );

    // 17b. Full drag-and-drop and copy/paste between the two panes. The
    // left pane browses /home/test, the right pane /home/test/Documents.
    {
        use file_manager_ops::{
            check_drop, clipboard_paths_text, external_drop_sources, model_drop_target,
            model_row_sources, paths_from_clipboard_text, DropCheck,
        };
        let home = PathBuf::from("/home/test");
        let docs = home.join("Documents");
        let left = FileManagerModel::new(Box::new(fixture()));
        let mut right = FileManagerModel::new(Box::new(fixture()));
        right
            .navigate_to(docs.clone())
            .expect("right pane in Documents");
        let row_of = |model: &FileManagerModel, name: &str| {
            model
                .visible_entries()
                .iter()
                .position(|(_, entry)| entry.name == name)
                .expect("row present")
        };

        // Copy in the left pane, paste into the right pane's folder; the
        // copied paths are also published as clipboard text.
        let fs = fixture();
        let alpha = model_row_sources(&left, &[row_of(&left, "alpha.txt")]);
        assert_eq!(alpha, vec![home.join("alpha.txt")]);
        let text = clipboard_paths_text(&alpha);
        assert_eq!(text, home.join("alpha.txt").display().to_string());
        assert_eq!(paths_from_clipboard_text(&text, &fs), alpha);
        let mut copy = file_manager_core::Clipboard {
            mode: file_manager_core::ClipboardMode::Copy,
            sources: alpha.clone(),
        };
        assert_eq!(copy.drop_stale_sources(&fs), 0);
        file_manager_core::paste_into(
            &fs,
            right.current_dir(),
            &copy.mode,
            &copy.sources,
            false,
            &|| false,
            &mut |_, _| {},
        )
        .expect("copy into the other pane");
        assert!(fs.exists(&docs.join("alpha.txt")));
        assert!(fs.exists(&home.join("alpha.txt")), "copy keeps the source");

        // Cut in the right pane, paste into the left pane's folder.
        let notes = model_row_sources(&right, &[row_of(&right, "notes.txt")]);
        let cut = file_manager_core::Clipboard {
            mode: file_manager_core::ClipboardMode::Cut,
            sources: notes.clone(),
        };
        file_manager_core::paste_into(
            &fs,
            left.current_dir(),
            &cut.mode,
            &cut.sources,
            false,
            &|| false,
            &mut |_, _| {},
        )
        .expect("cut into the other pane");
        assert!(fs.exists(&home.join("notes.txt")));
        assert!(!fs.exists(&docs.join("notes.txt")), "cut moves the source");

        // Drag budget.csv onto the Archive folder row in the same grid.
        let fs = fixture();
        let archive_row = row_of(&right, "Archive");
        let dest = model_drop_target(&right, archive_row);
        assert_eq!(dest, docs.join("Archive"), "a folder row is the target");
        let sources = model_row_sources(&right, &[row_of(&right, "budget.csv")]);
        let DropCheck::Transfer(sources) = check_drop(&sources, &dest) else {
            panic!("drop onto a folder row transfers");
        };
        file_manager_core::move_into(&fs, &dest, &sources, &|| false, &mut |_, _| {})
            .expect("drop onto folder row");
        assert!(fs.exists(&docs.join("Archive").join("budget.csv")));
        assert!(!fs.exists(&docs.join("budget.csv")));

        // Drag alpha.txt from the left grid onto a file row (or empty area)
        // of the right grid: it lands in the right pane's folder.
        let file_row = row_of(&right, "notes.txt");
        assert_eq!(model_drop_target(&right, file_row), docs);
        assert_eq!(
            model_drop_target(&right, 999),
            docs,
            "empty area below rows"
        );
        let sources = model_row_sources(&left, &[row_of(&left, "alpha.txt")]);
        let DropCheck::Transfer(sources) = check_drop(&sources, &docs) else {
            panic!("drop into the other pane transfers");
        };
        file_manager_core::move_into(&fs, &docs, &sources, &|| false, &mut |_, _| {})
            .expect("drop into the other pane");
        assert!(fs.exists(&docs.join("alpha.txt")));
        assert!(!fs.exists(&home.join("alpha.txt")));

        // Dropping onto a file row of the source's own folder is a no-op.
        let notes = model_row_sources(&right, &[row_of(&right, "notes.txt")]);
        assert_eq!(check_drop(&notes, &docs), DropCheck::AlreadyThere);

        // External OS drop (FilesDropped): existing local paths and
        // file:// URIs are copied into the pane's folder; missing ones and
        // non-file text are skipped.
        let dropped = vec![
            "file:///home/test/Documents/Archive/old.pdf".to_owned(),
            "/home/test/.hidden".to_owned(),
            "/home/test/missing.bin".to_owned(),
            "https://example.com/x".to_owned(),
        ];
        let external = external_drop_sources(&dropped, &fs);
        assert_eq!(
            external,
            vec![docs.join("Archive").join("old.pdf"), home.join(".hidden")]
        );
        let DropCheck::Transfer(external) = check_drop(&external, left.current_dir()) else {
            panic!("external drop transfers");
        };
        assert_eq!(external, vec![docs.join("Archive").join("old.pdf")]);
        file_manager_core::paste_into(
            &fs,
            left.current_dir(),
            &file_manager_core::ClipboardMode::Copy,
            &external,
            false,
            &|| false,
            &mut |_, _| {},
        )
        .expect("external drop copies");
        assert!(fs.exists(&home.join("old.pdf")));
        assert!(
            fs.exists(&docs.join("Archive").join("old.pdf")),
            "external drops copy; the source app keeps its file"
        );
        assert_eq!(
            external_drop_sources(&["file:///home/test/My%20Docs".to_owned()], &fs),
            Vec::<PathBuf>::new(),
            "percent-decoded, then skipped because it does not exist"
        );

        // Refuse dropping a folder into itself or a descendant.
        let docs_sources = model_row_sources(&left, &[row_of(&left, "Documents")]);
        assert_eq!(
            check_drop(&docs_sources, &docs),
            DropCheck::Refused("Cannot drop Documents into itself".to_owned())
        );
        assert!(matches!(
            check_drop(&docs_sources, &docs.join("Archive")),
            DropCheck::Refused(_)
        ));
        assert!(matches!(check_drop(&[], &docs), DropCheck::Refused(_)));

        // Clipboard text that is not a list of existing absolute paths is
        // not pasted as files.
        assert!(paths_from_clipboard_text("hello world", &fs).is_empty());
        assert!(paths_from_clipboard_text("/home/test\nrelative.txt", &fs).is_empty());
        assert!(paths_from_clipboard_text("", &fs).is_empty());
    }

    // 18. Sidebar places composition (FS-316/GH-025): standard quick places
    // for directories that exist, Home labeled "Home", then pinned bookmarks
    // deduped against the quick places.
    let home = PathBuf::from("/home/test");
    let bookmarks = vec![
        home.join("Documents"),
        // A bookmark on a standard place must not duplicate its row.
        file_manager_ops::root_dir(),
    ];
    let place_rows = file_manager_ops::place_rows(&home, &bookmarks);
    assert_eq!(place_rows[0].name, "Home");
    assert_eq!(place_rows[0].path, home);
    assert!(
        place_rows.iter().any(|row| row.name == "Filesystem root"),
        "the filesystem root is a quick place"
    );
    assert!(
        place_rows
            .iter()
            .filter(|row| row.name != "Home" && !row.name.starts_with("* "))
            .all(|row| row.path.is_dir()),
        "standard places only include directories that exist"
    );
    let pinned: Vec<&PathBuf> = place_rows
        .iter()
        .filter(|row| row.name.starts_with("* "))
        .map(|row| &row.path)
        .collect();
    assert_eq!(
        pinned,
        vec![&bookmarks[0]],
        "only bookmarks carry the pin marker"
    );
    let mut unique: Vec<PathBuf> = place_rows.iter().map(|row| row.path.clone()).collect();
    unique.sort();
    unique.dedup();
    assert_eq!(unique.len(), place_rows.len(), "no duplicate place rows");

    // 19. Listing robustness (FS-320): listings cap at 10,000 entries with a
    // truncation flag, and the interim sort keys re-order the listing without
    // touching the file system (GH-020).
    let big_fs = MockFs::new();
    big_fs
        .add_dir(std::path::Path::new("/home"))
        .expect("add /home");
    let big_home = PathBuf::from("/home/test");
    big_fs.add_dir(&big_home).expect("add big home");
    for index in 0..10_050u64 {
        big_fs
            .add_file(&big_home.join(format!("f{index:05}.txt")), index)
            .expect("add big file");
    }
    let mut big_model = FileManagerModel::new(Box::new(big_fs));
    assert_eq!(
        big_model.entries().len(),
        file_manager_core::LIST_CAP,
        "the listing is capped at the PRD limit"
    );
    assert!(big_model.listing_truncated(), "the cut is reported");
    assert!(big_model.status_text().contains("first 10000 shown"));
    big_model.set_sort(file_manager_core::SortKey::Size);
    let sizes: Vec<u64> = big_model.entries().iter().map(|entry| entry.size).collect();
    assert!(
        sizes.windows(2).all(|pair| pair[0] <= pair[1]),
        "sort by size is ascending inside the capped listing"
    );
    big_model.set_sort(file_manager_core::SortKey::Name);
    assert_eq!(big_model.entries()[0].name, "f00000.txt");
    assert_eq!(big_model.sort_key(), file_manager_core::SortKey::Name);

    // 20. Dialog presentation lifecycle & bounds verification (B-647 / FS-319):
    // Exercise prompt, confirm, and message dialogs; check window titles,
    // focused widgets, visibility flags, and verify that the dialog window
    // and its action controls maintain valid geometry bounds.
    let dialog = file_manager_ops::build_dialog(&mut ui).expect("build dialog");
    assert_eq!(
        ui.widget(dialog.window).and_then(|spec| spec.text.clone()),
        Some("File Manager dialog".to_owned()),
        "dialog starts with distinct window title"
    );
    assert_eq!(
        ui.widget(dialog.window).and_then(|spec| spec.size),
        Some((460, 240)),
        "dialog window has positive configured size"
    );

    // Prompt presentation:
    file_manager_ops::show_dialog(&mut ui, &dialog, "New Folder", "Folder name:", "Untitled")
        .expect("prompt");
    assert!(dialog.is_visible());
    assert_eq!(ui.focused(), Some(dialog.input));
    assert_eq!(
        ui.widget(dialog.window).and_then(|spec| spec.text.clone()),
        Some("New Folder".to_owned())
    );

    // Confirm presentation (delete):
    file_manager_ops::show_confirm(&mut ui, &dialog, "Delete", "Move 1 item(s) to the trash?")
        .expect("confirm");
    assert!(dialog.is_visible());
    assert_eq!(ui.focused(), Some(dialog.ok));
    assert_eq!(
        ui.widget(dialog.window).and_then(|spec| spec.text.clone()),
        Some("Delete".to_owned())
    );

    // Message presentation (about):
    file_manager_ops::show_message(&mut ui, &dialog, "About", "Native GUI 1.0.0 · MIT")
        .expect("message");
    assert!(dialog.is_visible());
    assert_eq!(ui.focused(), Some(dialog.ok));
    assert_eq!(
        ui.widget(dialog.window).and_then(|spec| spec.text.clone()),
        Some("About".to_owned())
    );

    // Geometry verification: action controls must not collide if laid out.
    // The message presentation hides Cancel, so only compare when it is shown.
    if !ui.is_visible(dialog.cancel) {
        assert_eq!(
            ui.widget(dialog.cancel).and_then(|spec| spec.size),
            Some((0, 0)),
            "hidden cancel button takes no space"
        );
    } else if let (Some(ok_spec), Some(cancel_spec)) =
        (ui.widget(dialog.ok), ui.widget(dialog.cancel))
    {
        if let (Some((ox, _)), Some((cx, _)), Some((ow, _)), Some((cw, _))) = (
            ok_spec.position,
            cancel_spec.position,
            ok_spec.size,
            cancel_spec.size,
        ) {
            assert!(
                ox + ow <= cx || cx + cw <= ox,
                "dialog action buttons must not collide horizontally"
            );
        }
    }

    // Hide dialog:
    file_manager_ops::hide_dialog(&mut ui, &dialog).expect("hide");
    assert!(!dialog.is_visible());

    // 21. Column alignment & SplitPane split_ratio regression (B-1145):
    // Headers and rows must align column start positions, and DeclarativeUi
    // SplitPane with split_ratio must set WidgetSpec.split_ratio.
    use native_gui::declarative::{DeclarativeUi, SplitPane};
    let mut split_id = native_gui::WidgetId(0);
    let mut split_node = SplitPane::with_ratio(28).bind_id(&mut split_id);
    let rendered_split = ui.render(&mut split_node).expect("render split");
    assert_eq!(
        ui.widget(rendered_split).and_then(|w| w.split_ratio),
        Some(28),
        "B-1145: Declarative SplitPane with split_ratio must populate WidgetSpec"
    );

    let max_size = file_manager_core::compute_max_size_width(fixture().list(&home).unwrap().iter());
    assert!(max_size >= 6);
    let header = file_manager_core::format_aligned_file_header(max_size);
    let row1 = file_manager_core::format_aligned_file_row(
        "dir",
        "-",
        "2026-01-10 09:30:00",
        "Documents",
        max_size,
    );
    let row2 = file_manager_core::format_aligned_file_row(
        "txt",
        "4.0 KB",
        "2026-01-10 09:30:00",
        "notes.txt",
        max_size,
    );
    // Find column start indices:
    let header_mod_idx = header.find("Modified").expect("Modified in header");
    let row1_mod_idx = row1.find("2026-01-10").expect("Modified in row1");
    let row2_mod_idx = row2.find("2026-01-10").expect("Modified in row2");
    assert_eq!(
        header_mod_idx, row1_mod_idx,
        "Modified column must align with header"
    );
    assert_eq!(
        row1_mod_idx, row2_mod_idx,
        "Modified column must align across rows"
    );

    let header_name_idx = header.find("Name").expect("Name in header");
    let row1_name_idx = row1.find("Documents").expect("Name in row1");
    let row2_name_idx = row2.find("notes.txt").expect("Name in row2");
    assert_eq!(
        header_name_idx, row1_name_idx,
        "Name column must align with header"
    );
    assert_eq!(
        row1_name_idx, row2_name_idx,
        "Name column must align across rows"
    );

    // 22. Rename collision rejection & no-overwrite guard (B-1451):
    // Renaming onto an existing entry must return FsError::AlreadyExists
    // without altering either file; renaming to the same name is a no-op.
    let mut collision_model = FileManagerModel::new(Box::new(fixture()));
    collision_model
        .navigate_to(home.join("Documents"))
        .expect("nav docs");
    let notes_path = home.join("Documents").join("notes.txt");
    let rename_err = collision_model
        .rename_path(&notes_path, "budget.csv")
        .unwrap_err();
    assert!(
        matches!(rename_err, file_manager_core::FsError::AlreadyExists),
        "B-1451: rename onto existing destination must return AlreadyExists"
    );
    assert!(
        collision_model
            .entries()
            .iter()
            .any(|e| e.name == "notes.txt"),
        "source entry preserved"
    );
    assert!(
        collision_model
            .entries()
            .iter()
            .any(|e| e.name == "budget.csv"),
        "destination entry preserved"
    );
    collision_model
        .rename_path(&notes_path, "notes.txt")
        .expect("same-name rename no-op");

    println!(
        "mock_file_manager PASS — 23 scenarios, {} widgets, {} visible entries, status: {}",
        ui.widget_count(),
        rows.len(),
        model.status_text()
    );
}
