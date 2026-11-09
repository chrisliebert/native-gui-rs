//! Headless walkthrough of the textpad document model (default features, no
//! display needed). Exercises `examples/common/textpad_core.rs` (backlog
//! B-039; polish pack APP-001, backlog B-274) and mirrors the textpad widget
//! graph through the Mock backend.
//!
//! Consumes the textpad half of B-040 (`mock_textpad.rs`); the calculator half
//! was delivered as `mock_calculator.rs` under B-033.

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use native_gui::backend::mock::MockBackend;
use native_gui::{Ui, WidgetKind};

#[path = "common/text_editor_core.rs"]
mod text_editor_core;

use text_editor_core::{Document, RecentFiles, MAX_RECENT_FILES};

fn temp_file() -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    std::env::temp_dir().join(format!("native_gui_mock_text_editor_{nanos}.txt"))
}

fn temp_dir() -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("native_gui_mock_text_editor_dir_{nanos}"));
    std::fs::create_dir_all(&dir).unwrap();
    dir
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
    assert_eq!(doc.line_offset(1), Some(0));
    assert!(!doc.take_disk_change());
    assert!(!doc.reload(false).unwrap());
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

    // 8. Undo/redo groups edits (APP-001, B-274).
    let mut history_doc = Document::new();
    history_doc.set_text("one".to_owned());
    history_doc.commit_edit();
    history_doc.set_text("two".to_owned());
    history_doc.commit_edit();
    let undo_ok = history_doc.undo() && history_doc.text() == "one";
    let redo_ok = history_doc.can_redo() && history_doc.redo() && history_doc.text() == "two";
    check(
        "undo/redo step through committed edits",
        undo_ok && redo_ok,
        &mut passed,
        &mut failed,
    );

    // 9. A burst of typing collapses into one undo step.
    let mut burst = Document::new();
    for text in ["h", "he", "hel", "hell"] {
        burst.set_text(text.to_owned());
    }
    burst.commit_edit();
    check(
        "typing burst commits as one undo step",
        burst.undo() && burst.text().is_empty() && !burst.can_undo(),
        &mut passed,
        &mut failed,
    );

    // 10. The save point drives the dirty flag (content-based).
    let save_path = temp_file();
    let mut saved = Document::new();
    saved.set_text("first".to_owned());
    saved.commit_edit();
    saved.save_as(&save_path).expect("save as");
    let clean_after_save = !saved.is_dirty();
    saved.set_text("second".to_owned());
    saved.commit_edit();
    let dirty_after_edit = saved.is_dirty();
    let clean_after_undo = saved.undo() && saved.text() == "first" && !saved.is_dirty();
    let dirty_after_redo = saved.redo() && saved.text() == "second" && saved.is_dirty();
    check(
        "undo past the save point clears and redo restores dirty",
        clean_after_save && dirty_after_edit && clean_after_undo && dirty_after_redo,
        &mut passed,
        &mut failed,
    );
    let _ = std::fs::remove_file(&save_path);

    // 11. Find next wraps and honours case sensitivity.
    let mut finder = Document::new();
    finder.set_text("Alpha beta Alpha".to_owned());
    let find_ok = finder.find_next("Alpha", 1, true) == Some(11)
        && finder.find_next("Alpha", 12, true) == Some(0)
        && finder.find_next("alpha", 0, false) == Some(0)
        && finder.find_next("alpha", 0, true).is_none()
        && finder.match_count("alpha", false) == 2
        && finder.match_ordinal("Alpha", 11, true) == Some(2)
        && finder.match_ordinal("Alpha", 0, true) == Some(1);
    check(
        "find next wraps, reports counts, respects case",
        find_ok,
        &mut passed,
        &mut failed,
    );

    // 12. Replace all rewrites every match as a single undo step.
    let mut replacer = Document::new();
    replacer.set_text("cat dog cat bird cat".to_owned());
    replacer.commit_edit();
    let replaced = replacer.replace_all("cat", "fox", true);
    let replaced_text = replacer.text().to_owned();
    let undo_restores = replacer.undo() && replacer.text() == "cat dog cat bird cat";
    check(
        "replace all rewrites matches and undoes as one step",
        replaced == 3 && replaced_text == "fox dog fox bird fox" && undo_restores,
        &mut passed,
        &mut failed,
    );

    // 13. Replace next advances through the document.
    let mut stepper = Document::new();
    stepper.set_text("one two one".to_owned());
    stepper.commit_edit();
    let first_replace = stepper.replace_next("one", "1", 0, true) == Some(0);
    let second_replace = stepper.replace_next("one", "1", 1, true) == Some(6);
    check(
        "replace next advances match by match",
        first_replace && second_replace && stepper.text() == "1 two 1",
        &mut passed,
        &mut failed,
    );

    // 14. Recent files dedupe, cap, and persist as versioned JSON.
    let data_dir = temp_dir();
    let recent_file = RecentFiles::default_path(&data_dir);
    let mut recent = RecentFiles::default();
    for index in 0..(MAX_RECENT_FILES + 3) {
        recent.record(PathBuf::from(format!("/tmp/doc-{index}.txt")).as_path());
    }
    let capped = recent.len() == MAX_RECENT_FILES;
    recent.record(PathBuf::from("/tmp/doc-5.txt").as_path());
    let deduped = recent.len() == MAX_RECENT_FILES
        && recent.files().first() == Some(&PathBuf::from("/tmp/doc-5.txt"));
    let persisted = recent.save(&recent_file).is_ok()
        && RecentFiles::load(&recent_file).files() == recent.files();
    recent.remove(PathBuf::from("/tmp/doc-5.txt").as_path());
    let removed = recent.files().first() != Some(&PathBuf::from("/tmp/doc-5.txt"));
    recent.clear();
    let cleared = recent.is_empty();
    let foreign_version = {
        std::fs::write(
            &recent_file,
            "{\"version\": 99, \"files\": [\"/tmp/other.txt\"]}",
        )
        .unwrap();
        RecentFiles::load(&recent_file).is_empty()
    };
    let _ = std::fs::remove_dir_all(&data_dir);
    check(
        "recent files dedupe, cap, persist, and reject foreign versions",
        capped && deduped && persisted && removed && cleared && foreign_version,
        &mut passed,
        &mut failed,
    );

    // 15. Mirror the textpad widget graph through the Mock backend.
    let mut ui = Ui::new(MockBackend::default());
    let window = ui
        .create(WidgetKind::Window, Some("Text Editor (Mock)"))
        .expect("window");
    let container = ui.create(WidgetKind::Container, None).expect("container");
    let text_area = ui
        .create(WidgetKind::TextArea, Some("Draft one"))
        .expect("text area");
    let find_input = ui
        .create(WidgetKind::TextInput, Some(""))
        .expect("find input");
    let recents = ui.create(WidgetKind::DataList, None).expect("recents list");
    let status = ui
        .create(WidgetKind::Label, Some("Untitled"))
        .expect("status");
    ui.attach(window, container).expect("attach container");
    ui.attach(container, text_area).expect("attach text area");
    ui.attach(container, find_input).expect("attach find input");
    ui.attach(container, recents).expect("attach recents list");
    ui.attach(container, status).expect("attach status");
    ui.show(window).expect("show window");

    check(
        "mock widget graph populated",
        ui.widget_count() == 6 && ui.backend().shown == vec![window],
        &mut passed,
        &mut failed,
    );

    if failed > 0 {
        println!("mock_text_editor FAIL — {failed} scenario(s) failed");
        std::process::exit(1);
    }
    println!("mock_text_editor PASS — {passed} scenarios");
}
