//! Headless walkthrough of the MarkPad document engine (default features, no
//! display).
//!
//! Proves the GH-073…GH-076 engine semantics of
//! `examples/common/markdown_core.rs` (MD-002 / B-794) on real files in the
//! system temp directory: byte-identical open/save, live-preview spans,
//! formatting commands, drag-and-drop translation, and undo/redo. The native
//! shell and `RichText` styling arrive with MD-003/MD-006 (epic B-792).
//! Design: `docs/prds/prd-markpad.md`.

#[path = "common/markdown_core.rs"]
mod markdown_core;

use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use markdown_core::{analyze, Document, DropPayload, InlineFormat, LinePrefix, Role};

fn temp_dir() -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock should be after the epoch")
        .as_nanos();
    std::env::temp_dir().join(format!("native_gui_mock_markdown_editor_{nanos}"))
}

fn check(name: &str, ok: bool, passed: &mut i32, failed: &mut i32) {
    if ok {
        *passed += 1;
        println!("  ok   {name}");
    } else {
        *failed += 1;
        println!("  FAIL {name}");
    }
}

fn main() {
    let (mut passed, mut failed) = (0, 0);
    let dir = temp_dir();
    fs::create_dir_all(dir.join("img")).expect("temp dir");
    let path = dir.join("notes.md");
    let original = "# Notes\r\n\r\nSome *text* here.\r\n";
    fs::write(&path, original).expect("seed file");

    println!("mock_markdown_editor: open → format → drop → undo → save → reopen");

    let mut doc = Document::open(&path).expect("open");
    check(
        "open is clean",
        !doc.is_dirty() && doc.title() == "notes.md — Markdown Editor",
        &mut passed,
        &mut failed,
    );
    doc.save().expect("save untouched");
    check(
        "untouched save is byte-identical (CRLF kept)",
        fs::read(&path).unwrap() == original.as_bytes(),
        &mut passed,
        &mut failed,
    );

    let spans = doc.spans();
    let heading = spans
        .iter()
        .any(|s| s.role == Role::Heading(1) && doc.text()[s.range.clone()].starts_with("# Notes"));
    let emphasis = spans
        .iter()
        .any(|s| s.role == Role::Emphasis && &doc.text()[s.range.clone()] == "*text*");
    check(
        "live spans cover heading and emphasis",
        heading && emphasis,
        &mut passed,
        &mut failed,
    );

    let here = doc.text().find("here").unwrap();
    doc.set_selection(here..here + 4);
    doc.toggle_inline(InlineFormat::Bold);
    check(
        "bold wraps the selection and keeps it on the content",
        doc.text().contains("**here**")
            && &doc.text()[doc.selection()] == "here"
            && doc.format_at_caret().bold,
        &mut passed,
        &mut failed,
    );

    let end = doc.text().len();
    doc.set_selection(end..end);
    doc.insert("first\r\nsecond");
    let start = end;
    doc.set_selection(start..doc.text().len());
    doc.toggle_line_prefix(LinePrefix::Task);
    check(
        "task list applies per line with CRLF preserved",
        doc.text().ends_with("- [ ] first\r\n- [ ] second"),
        &mut passed,
        &mut failed,
    );

    let image = dir.join("img").join("chart.png");
    let caret = doc.text().len();
    let dropped = doc.apply_drop(caret, &DropPayload::Files(vec![image]));
    check(
        "dropped image becomes relative image markdown",
        dropped == "![chart](img/chart.png)",
        &mut passed,
        &mut failed,
    );
    let url = doc.apply_drop(
        doc.text().len(),
        &DropPayload::Url("https://example.com/guide".into()),
    );
    check(
        "dropped URL becomes an autolink",
        url == "<https://example.com/guide>",
        &mut passed,
        &mut failed,
    );
    let has_image = analyze(doc.text()).iter().any(|s| {
        s.role
            == Role::Image {
                url: "img/chart.png".into(),
            }
    });
    check(
        "dropped image parses as an image span",
        has_image,
        &mut passed,
        &mut failed,
    );

    doc.undo();
    let undone =
        !doc.text().contains("<https://example.com/guide>") && doc.text().contains("![chart]");
    doc.redo();
    check(
        "drop is one undo step and redo restores it",
        undone && doc.text().ends_with("<https://example.com/guide>"),
        &mut passed,
        &mut failed,
    );

    let dirty = doc.is_dirty() && doc.title().starts_with("• ");
    doc.save().expect("save edits");
    let reopened = Document::open(&path).expect("reopen");
    check(
        "dirty title, save, and reopen round-trip the edits",
        dirty && !doc.is_dirty() && reopened.text() == doc.text(),
        &mut passed,
        &mut failed,
    );

    let stats = reopened.stats();
    check(
        "status stats count words",
        stats.words == 6 && stats.line == 1,
        &mut passed,
        &mut failed,
    );

    fs::remove_dir_all(&dir).ok();
    if failed == 0 {
        println!("mock_markdown_editor PASS — {passed} scenarios");
    } else {
        println!(
            "mock_markdown_editor FAIL — {failed} of {} scenarios failed",
            passed + failed
        );
        std::process::exit(1);
    }
}
