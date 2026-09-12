//! Headless walkthrough of the notepad document model (default features, no
//! display needed). Exercises `examples/common/notepad_core.rs` (backlog
//! B-039) and mirrors the notepad widget graph through the Mock backend.
//!
//! Consumes the notepad half of B-040 (`mock_notepad.rs`); the calculator half
//! was delivered as `mock_calculator.rs` under B-033.

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use native_gui_rs::backend::mock::MockBackend;
use native_gui_rs::{Ui, WidgetKind};

#[path = "common/notepad_core.rs"]
mod notepad_core;

use notepad_core::Document;

fn temp_file() -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    std::env::temp_dir().join(format!("ngrs_mock_notepad_{nanos}.txt"))
}

fn main() {
    let mut passed = 0;
    let mut failed = 0;

    fn check(name: &str, ok: bool, passed: &mut i32, failed: &mut i32) {
        if ok {
            println!("[pass] {name}");
            *passed += 1;
        } else {
            println!("[fail] {name}");
            *failed += 1;
        }
    }

    // 1. New document starts clean.
    let mut doc = Document::new();
    check(
        "new document is empty and clean",
        doc.text().is_empty() && !doc.is_dirty(),
        &mut passed,
        &mut failed,
    );

    // 2. Editing marks the document dirty.
    doc.set_text("Draft one".to_owned());
    check(
        "editing marks dirty",
        doc.is_dirty(),
        &mut passed,
        &mut failed,
    );

    // 3. Save with no target reports none.
    check(
        "save without target returns None",
        matches!(doc.save(), Ok(None)),
        &mut passed,
        &mut failed,
    );

    // 4. Save As sets the path and clears the dirty flag.
    let path = temp_file();
    doc.save_as(&path).expect("save as");
    check(
        "save_as sets path and clears dirty",
        doc.path() == Some(path.as_path()) && !doc.is_dirty(),
        &mut passed,
        &mut failed,
    );

    // 5. Re-open a modified copy through the model.
    let mut second = Document::new();
    second.open(&path).expect("open");
    check(
        "open restores content",
        second.text() == "Draft one" && !second.is_dirty(),
        &mut passed,
        &mut failed,
    );

    // 6. New resets everything.
    second.new_document();
    check(
        "new_document resets state",
        second.text().is_empty() && !second.is_dirty(),
        &mut passed,
        &mut failed,
    );

    // 7. Opening a missing file errors instead of panicking.
    let missing = temp_file();
    check(
        "missing file errors",
        doc.open(&missing).is_err(),
        &mut passed,
        &mut failed,
    );

    let _ = std::fs::remove_file(&path);

    // 8. Mirror the notepad widget graph through the Mock backend.
    let mut ui = Ui::new(MockBackend::default());
    let window = ui
        .create(WidgetKind::Window, Some("Notepad (Mock)"))
        .expect("window");
    let container = ui.create(WidgetKind::Container, None).expect("container");
    let text_area = ui
        .create(WidgetKind::TextArea, Some("Draft one"))
        .expect("text area");
    let status = ui
        .create(WidgetKind::Label, Some("Untitled"))
        .expect("status");
    ui.attach(window, container).expect("attach container");
    ui.attach(container, text_area).expect("attach text area");
    ui.attach(container, status).expect("attach status");
    ui.show(window).expect("show window");

    check(
        "mock widget graph populated",
        ui.widget_count() == 4 && ui.backend().shown == vec![window],
        &mut passed,
        &mut failed,
    );

    if failed > 0 {
        println!("mock_notepad FAIL — {failed} scenario(s) failed");
        std::process::exit(1);
    }
    println!("mock_notepad PASS — {passed} scenarios");
}
