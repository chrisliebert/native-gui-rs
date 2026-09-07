//! Headless walkthrough of the file manager core (Mock backend + `MockFs`).
//!
//! Runs with default features — no display needed (PRD story GH-033). The
//! walkthrough exercises the `FileManagerModel` state machine against an
//! in-memory file system, then mirrors the widget graph through the Mock
//! backend to prove the UI plumbing compiles and populates headlessly.

use std::path::PathBuf;

use native_gui_rs::backend::mock::MockBackend;
use native_gui_rs::{Ui, WidgetKind};

#[path = "common/file_manager_core.rs"]
mod file_manager_core;

use file_manager_core::{DeleteOutcome, FileManagerModel, Fs, MockFs, OpenOutcome};

/// Shared fixture: `/home/test` with Documents, a hidden file, and a file.
fn fixture() -> MockFs {
    let fs = MockFs::new();
    fs.add_dir(std::path::Path::new("/home")).expect("add /home");
    let home = PathBuf::from("/home/test");
    fs.add_dir(&home).expect("add home");
    fs.add_dir(&home.join("Documents")).expect("add Documents");
    fs.add_file(&home.join("Documents").join("notes.txt"), 120)
        .expect("add notes.txt");
    fs.add_file(&home.join("Documents").join("budget.csv"), 4096)
        .expect("add budget.csv");
    fs.add_dir(&home.join("Documents").join("Archive"))
        .expect("add Archive");
    fs.add_file(&home.join("Documents").join("Archive").join("old.pdf"), 1024)
        .expect("add old.pdf");
    fs.add_file(&home.join("alpha.txt"), 30).expect("add alpha.txt");
    fs.add_file(&home.join(".hidden"), 10).expect("add .hidden");
    fs
}

fn main() {
    // The real file system is part of the same core; touch it once so the
    // module is exercised in headless builds too.
    let real = file_manager_core::RealFs::new();
    println!("Real home directory: {}", real.home_dir().display());

    let fs = std::rc::Rc::new(fixture());
    let mut model = FileManagerModel::new(Box::new(fs.clone()));

    // 1. Initial listing: home folder, hidden entries excluded.
    assert_eq!(model.current_dir(), std::path::Path::new("/home/test"));
    let visible = model.visible_entries();
    assert_eq!(visible.len(), 2);
    assert!(visible.iter().any(|(_, entry)| entry.name == "Documents"));
    assert!(visible.iter().any(|(_, entry)| entry.name == "alpha.txt"));

    // 2. Navigate into Documents; directories sort first.
    let docs = PathBuf::from("/home/test/Documents");
    model.navigate_to(docs.clone()).expect("navigate to Documents");
    let names: Vec<String> = model.entries().iter().map(|entry| entry.name.clone()).collect();
    assert_eq!(names[0], "Archive");
    assert!(names.contains(&"budget.csv".to_string()));
    assert!(names.contains(&"notes.txt".to_string()));

    // 3. Open a file with the default app (dispatched, not launched).
    let idx = model.entries().iter().position(|entry| entry.name == "notes.txt").unwrap();
    model.select(vec![idx]);
    match model.open_selected().expect("open notes.txt") {
        OpenOutcome::Launched(path) => assert_eq!(path, docs.join("notes.txt")),
        other => panic!("unexpected outcome: {other:?}"),
    }

    // 4. New folder, rename, delete to trash.
    model.new_folder("Invoices").expect("new folder");
    let idx = model.entries().iter().position(|entry| entry.name == "Invoices").unwrap();
    model.select(vec![idx]);
    model.rename_selected("Invoices-2026").expect("rename");
    model.delete_selected().expect("delete to trash");

    // 5. Copy a file into the parent folder.
    let idx = model.entries().iter().position(|entry| entry.name == "budget.csv").unwrap();
    model.select(vec![idx]);
    model.copy_selected().expect("copy");
    model.up().expect("up to home");
    model.paste(false, &mut |_, _| {}).expect("paste");
    assert!(model.entries().iter().any(|entry| entry.name == "budget.csv"));

    // 6. Filter narrows the listing.
    model.set_filter("bud".to_string());
    assert_eq!(model.visible_entries().len(), 1);
    model.set_filter(String::new());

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
        .map(|(_, entry)| vec![entry.name.clone(), file_manager_core::human_size(entry.size)])
        .collect();
    ui.set_data_grid_rows(grid, &rows).expect("populate grid");
    ui.set_text(status, &model.status_text()).expect("status text");
    ui.show(window).expect("show window");

    println!(
        "mock_file_manager PASS — {} widgets, {} visible entries, status: {}",
        ui.widget_count(),
        rows.len(),
        model.status_text()
    );
}
