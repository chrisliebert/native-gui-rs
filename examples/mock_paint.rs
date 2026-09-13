//! Headless walkthrough of the paint engine (default features, no display).
//!
//! Proves the "open an image, edit it, save it" loop of
//! `examples/common/paint_core.rs` (PA-100 / B-248) on real files in the
//! system temp directory. Design: `docs/prd-paint-app.md`.

#[path = "common/paint_core.rs"]
mod paint_core;

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use paint_core::{PaintDocument, PaintTool, Rgba8Image, StrokeOutcome, WHITE};

fn temp_path(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock should be after the epoch")
        .as_nanos();
    std::env::temp_dir().join(format!("ngrs_mock_paint_{nanos}_{name}"))
}

fn red() -> [u8; 4] {
    [200, 40, 40, 255]
}

fn blue() -> [u8; 4] {
    [40, 80, 200, 255]
}

fn check(name: &str, ok: bool, passed: &mut i32, failed: &mut i32) {
    if ok {
        println!("[pass] {name}");
        *passed += 1;
    } else {
        println!("[fail] {name}");
        *failed += 1;
    }
}

fn painted_count(doc: &PaintDocument, color: [u8; 4]) -> usize {
    (0..doc.height())
        .map(|y| {
            (0..doc.width())
                .filter(|x| doc.pixel(*x as i32, y as i32) == Some(color))
                .count()
        })
        .sum()
}

fn main() {
    let mut passed = 0;
    let mut failed = 0;

    // 1. A new document is a clean white canvas.
    let doc = PaintDocument::new(64, 48).expect("new document");
    check(
        "new document is white, clean, and undo-free",
        doc.pixel(0, 0) == Some(WHITE) && !doc.dirty() && !doc.can_undo(),
        &mut passed,
        &mut failed,
    );

    // 2. Open a real image file.
    let fixture = temp_path("fixture.png");
    let edited = temp_path("edited.png");
    let base = Rgba8Image::new_filled(48, 36, [190, 215, 245, 255]).expect("fixture image");
    base.save_png(&fixture).expect("write fixture");
    let mut opened = PaintDocument::open(&fixture).expect("open fixture");
    check(
        "open reads the image and starts clean",
        opened.width() == 48
            && opened.height() == 36
            && opened.pixel(0, 0) == Some([190, 215, 245, 255])
            && !opened.dirty(),
        &mut passed,
        &mut failed,
    );

    // 3. Edit the opened image with a shape tool.
    opened.set_primary(red());
    opened.set_tool(PaintTool::Line);
    opened.begin_stroke(4, 4);
    opened.stroke_to(40, 28);
    let line_rect = opened.end_stroke().expect("line commits");
    check(
        "edit an opened image: line tool commits a change",
        opened.pixel(40, 28) == Some(red())
            && opened.dirty()
            && line_rect.width > 30
            && opened.undo_depth() == 1,
        &mut passed,
        &mut failed,
    );

    // 4. Save the edit and reopen it from disk.
    opened.save_png(&edited).expect("save edited image");
    let reopened = PaintDocument::open(&edited).expect("reopen edited image");
    check(
        "save and reopen: edit persisted, background preserved",
        reopened.pixel(40, 28) == Some(red())
            && reopened.pixel(47, 0) == Some([190, 215, 245, 255])
            && !reopened.dirty(),
        &mut passed,
        &mut failed,
    );

    // 5. Freehand pencil with an adjustable disc brush.
    let mut pencil = PaintDocument::new(64, 64).expect("pencil doc");
    pencil.set_primary(red());
    pencil.set_brush_size(3);
    pencil.begin_stroke(10, 10);
    pencil.stroke_to(40, 30);
    pencil.end_stroke().expect("pencil commits");
    check(
        "pencil paints a freehand stroke with a wide brush",
        painted_count(&pencil, red()) >= 30 && pencil.pixel(10, 10) == Some(red()),
        &mut passed,
        &mut failed,
    );

    // 6. Eraser writes transparency, not white.
    let mut eraser = PaintDocument::new(48, 48).expect("eraser doc");
    eraser.set_primary(red());
    eraser.set_brush_size(10);
    eraser.begin_stroke(24, 24);
    eraser.end_stroke();
    eraser.set_tool(PaintTool::Eraser);
    eraser.set_brush_size(4);
    eraser.begin_stroke(24, 24);
    eraser.end_stroke();
    check(
        "eraser clears to transparent",
        eraser.pixel(24, 24) == Some([0, 0, 0, 0]),
        &mut passed,
        &mut failed,
    );

    // 7. Rectangle tools: outline stays hollow, filled covers the interior.
    let mut rect = PaintDocument::new(48, 48).expect("rect doc");
    rect.set_primary(blue());
    rect.set_tool(PaintTool::Rectangle);
    rect.begin_stroke(8, 8);
    rect.stroke_to(40, 40);
    rect.end_stroke().expect("rect commits");
    let outline_ok = rect.pixel(8, 20) == Some(blue()) && rect.pixel(24, 24) == Some(WHITE);
    rect.set_shape_filled(true);
    rect.begin_stroke(8, 8);
    rect.stroke_to(40, 40);
    rect.end_stroke().expect("filled rect commits");
    check(
        "rectangle: outline hollow, filled covers interior",
        outline_ok && rect.pixel(24, 24) == Some(blue()),
        &mut passed,
        &mut failed,
    );

    // 8. Ellipse stays hollow and reaches its extremes.
    let mut ellipse = PaintDocument::new(60, 60).expect("ellipse doc");
    ellipse.set_primary(red());
    ellipse.set_tool(PaintTool::Ellipse);
    ellipse.begin_stroke(10, 15);
    ellipse.stroke_to(50, 45);
    ellipse.end_stroke().expect("ellipse commits");
    check(
        "ellipse touches its extremes and stays hollow",
        ellipse.pixel(30, 15) == Some(red())
            && ellipse.pixel(10, 30) == Some(red())
            && ellipse.pixel(30, 30) == Some(WHITE),
        &mut passed,
        &mut failed,
    );

    // 9. Flood fill is bounded by an enclosed outline.
    let mut fill = PaintDocument::new(60, 60).expect("fill doc");
    fill.set_primary([0, 0, 0, 255]);
    fill.set_tool(PaintTool::Rectangle);
    fill.begin_stroke(10, 10);
    fill.stroke_to(50, 50);
    fill.end_stroke().expect("barrier commits");
    fill.set_tool(PaintTool::FloodFill);
    fill.set_primary(blue());
    let fill_outcome = fill.begin_stroke(30, 30);
    check(
        "flood fill colors the enclosed region only",
        fill_outcome == StrokeOutcome::Committed
            && fill.pixel(30, 30) == Some(blue())
            && fill.pixel(5, 5) == Some(WHITE)
            && fill.pixel(55, 55) == Some(WHITE),
        &mut passed,
        &mut failed,
    );
    let noop = fill.begin_stroke(30, 30);
    check(
        "flood fill is a no-op when the region already matches",
        noop == StrokeOutcome::NoOp,
        &mut passed,
        &mut failed,
    );

    // 10. Eyedropper samples a color without touching history.
    let mut picker = PaintDocument::new(32, 32).expect("picker doc");
    picker.set_primary(red());
    picker.begin_stroke(16, 16);
    picker.end_stroke();
    let undo_before = picker.undo_depth();
    picker.set_tool(PaintTool::Eyedropper);
    picker.set_primary([1, 2, 3, 255]);
    let picked = picker.begin_stroke(16, 16);
    check(
        "eyedropper samples the pixel and keeps history clean",
        picked == StrokeOutcome::Picked(red())
            && picker.primary() == red()
            && picker.undo_depth() == undo_before,
        &mut passed,
        &mut failed,
    );

    // 11. Undo and redo restore exact pixels.
    let mut history = PaintDocument::new(40, 40).expect("history doc");
    history.set_primary(red());
    history.begin_stroke(5, 5);
    history.stroke_to(30, 5);
    history.end_stroke().expect("stroke commits");
    history.undo().expect("undo");
    let undone = history.pixel(20, 5) == Some(WHITE);
    history.redo().expect("redo");
    check(
        "undo restores and redo reapplies the stroke",
        undone && history.pixel(20, 5) == Some(red()),
        &mut passed,
        &mut failed,
    );

    // 12. History eviction keeps the newest steps within the byte cap.
    let mut capped = PaintDocument::with_history_capacity(48, 48, 1).expect("capped doc");
    capped.set_primary(red());
    capped.begin_stroke(10, 10);
    capped.end_stroke();
    capped.begin_stroke(30, 30);
    capped.end_stroke();
    capped.undo().expect("newest stroke undoes");
    check(
        "history evicts oldest patches under the byte cap",
        capped.undo_depth() == 0
            && capped.pixel(30, 30) == Some(WHITE)
            && capped.pixel(10, 10) == Some(red()),
        &mut passed,
        &mut failed,
    );

    // 13. Clear is one undoable operation.
    let mut clear_doc = PaintDocument::new(24, 24).expect("clear doc");
    clear_doc.set_primary(red());
    clear_doc.set_brush_size(8);
    clear_doc.begin_stroke(12, 12);
    clear_doc.end_stroke();
    clear_doc.clear().expect("clear commits");
    let cleared = clear_doc.pixel(12, 12) == Some(WHITE);
    clear_doc.undo().expect("clear undoes");
    check(
        "clear resets the canvas as a single undoable step",
        cleared && clear_doc.pixel(12, 12) == Some(red()),
        &mut passed,
        &mut failed,
    );

    // 14. JPEG export flattens transparency onto white.
    let jpeg_path = temp_path("flatten.jpg");
    let mut flat = PaintDocument::new(32, 32).expect("flat doc");
    flat.set_primary(red());
    flat.set_brush_size(24);
    flat.begin_stroke(16, 16);
    flat.end_stroke();
    flat.set_tool(PaintTool::Eraser);
    flat.begin_stroke(0, 0);
    flat.end_stroke();
    flat.save_jpeg(&jpeg_path, 90).expect("save jpeg");
    let decoded = Rgba8Image::open(&jpeg_path).expect("reopen jpeg");
    let corner = decoded.pixel(1, 1).expect("jpeg pixel");
    check(
        "jpeg export flattens transparency onto white",
        corner[3] == 255 && corner[..3].iter().all(|channel| *channel >= 200),
        &mut passed,
        &mut failed,
    );

    // 15. Malformed input fails with typed errors instead of panicking.
    let missing = temp_path("missing.png");
    check(
        "malformed and missing inputs return errors",
        Rgba8Image::decode_bytes(b"definitely not an image").is_err()
            && PaintDocument::open(&missing).is_err(),
        &mut passed,
        &mut failed,
    );

    for path in [&fixture, &edited, &jpeg_path] {
        let _ = std::fs::remove_file(path);
    }

    println!();
    if failed == 0 {
        println!("mock_paint PASS — {passed} scenarios");
    } else {
        eprintln!(
            "mock_paint FAIL — {failed} of {} scenarios failed",
            passed + failed
        );
        std::process::exit(1);
    }
}
