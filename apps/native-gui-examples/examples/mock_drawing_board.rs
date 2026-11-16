//! Headless walkthrough of the paint engine and shell command layer (default
//! features, no display).
//!
//! Proves the "open an image, edit it, save it" loop of
//! `examples/common/paint_core.rs` (PA-100 / B-248) on real files in the
//! system temp directory, plus the GH-059 keyboard-first, save-decision, and
//! close-guard flows of `examples/common/paint_shell_core.rs` (PA-101e /
//! B-305). Design: `docs/prds/prd-paint-app.md`.

#[path = "common/drawing_board_core.rs"]
mod paint_core;

#[path = "common/drawing_board_shell_core.rs"]
mod paint_shell_core;

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use paint_core::{PaintDocument, PaintTool, Rgba8Image, StrokeOutcome, WHITE};

fn temp_path(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock should be after the epoch")
        .as_nanos();
    std::env::temp_dir().join(format!("native_gui_mock_drawing_board_{nanos}_{name}"))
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

    let mut chars = paint_shell_core::TextCharFilter::default();
    chars.key_down(false);
    check(
        "Cocoa function keys are not text",
        chars.committed("\u{f702}").is_empty(),
        &mut passed,
        &mut failed,
    );
    let mut protected = PaintDocument::new(8, 8).unwrap();
    protected.begin_stroke(1, 1);
    protected.end_stroke();
    check(
        "new transparent canvas requires consent",
        !paint_shell_core::new_transparent_canvas(&mut protected, false).unwrap()
            && protected.dirty()
            && paint_shell_core::new_transparent_canvas(&mut protected, true).unwrap()
            && !protected.can_undo(),
        &mut passed,
        &mut failed,
    );

    transform_walkthrough();
    live_text_walkthrough();
    alpha_io_walkthrough();
    check(
        "crop/resize/rotate, live text and font accept/cancel, alpha import/export",
        true,
        &mut passed,
        &mut failed,
    );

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

    // 16. Keyboard map (GH-059): tool letters, history shortcuts, brackets.
    let palette_ok = paint_shell_core::PALETTE.len() == 16
        && paint_shell_core::PALETTE[0] == ("Black", [0, 0, 0])
        && paint_shell_core::PALETTE[4] == ("Red", [220, 30, 30]);
    let mapped_tool = paint_shell_core::key_action("L", false)
        == Some(paint_shell_core::KeyAction::SelectTool(PaintTool::Line));
    let mapped_history = paint_shell_core::key_action("z", true)
        == Some(paint_shell_core::KeyAction::Undo)
        && paint_shell_core::key_action("Y", true) == Some(paint_shell_core::KeyAction::Redo);
    let mapped_brackets = paint_shell_core::key_action("[", false)
        == Some(paint_shell_core::KeyAction::BrushSizeDelta(-1))
        && paint_shell_core::key_action("bracketright", false)
            == Some(paint_shell_core::KeyAction::BrushSizeDelta(1));
    check(
        "palette and keyboard map cover swatches, tool letters, history shortcuts, and bracket aliases",
        palette_ok
            && mapped_tool
            && mapped_history
            && mapped_brackets
            && paint_shell_core::key_action("q", false).is_none()
            && paint_shell_core::key_action("l", true).is_none(),
        &mut passed,
        &mut failed,
    );

    // 17. Brush deltas clamp at both ends of the engine's range.
    let mut sizes = PaintDocument::new(16, 16).expect("sizes doc");
    sizes.set_brush_size(3);
    let stepped = paint_shell_core::apply_brush_delta(&mut sizes, -1);
    sizes.set_brush_size(1);
    let floor = paint_shell_core::apply_brush_delta(&mut sizes, -1);
    sizes.set_brush_size(u32::MAX);
    let ceiling = paint_shell_core::apply_brush_delta(&mut sizes, 1);
    check(
        "brush deltas step, clamp at one, and respect the engine maximum",
        stepped == 2 && floor == 1 && (2..=32).contains(&ceiling),
        &mut passed,
        &mut failed,
    );

    // 18. Shell text: title/status track name, tool, and dirty state.
    let mut shell_doc = PaintDocument::new(64, 48).expect("shell doc");
    let (fresh_title, fresh_status) = paint_shell_core::shell_texts(&shell_doc);
    shell_doc.set_tool(PaintTool::Rectangle);
    shell_doc.set_primary(red());
    shell_doc.begin_stroke(6, 6);
    shell_doc.stroke_to(20, 20);
    shell_doc.end_stroke().expect("stroke");
    let (dirty_title, dirty_status) = paint_shell_core::shell_texts(&shell_doc);
    check(
        "shell text tracks the document name, tool, and dirty marker",
        fresh_title == "Drawing Board — Untitled"
            && fresh_status == "64×48 · Pencil · Untitled · saved"
            && dirty_title == "Drawing Board — Untitled *"
            && dirty_status.ends_with("· modified")
            && dirty_status.contains("Rectangle")
            && paint_shell_core::status_with_pointer(&shell_doc, 5, 7).ends_with("pos 5,7"),
        &mut passed,
        &mut failed,
    );

    // 19. Save decision and close guard (GH-056): existing path wins, else
    // app-data, else temp; the guard only asks while changes are unsaved.
    let app_data_path =
        paint_shell_core::save_path(&shell_doc, Some(std::path::Path::new("/app-data")));
    let app_data_ok = app_data_path
        == std::path::Path::new("/app-data")
            .join("native-gui")
            .join("paint")
            .join("untitled.png");
    let temp_fallback_ok =
        paint_shell_core::save_path(&shell_doc, None).starts_with(std::env::temp_dir());
    let guard_before =
        paint_shell_core::close_intent(&shell_doc) == paint_shell_core::CloseIntent::Confirm;
    let shell_save = temp_path("shell_save.png");
    paint_shell_core::save_document(&mut shell_doc, &shell_save).expect("shell save");
    let guard_after = paint_shell_core::close_intent(&shell_doc)
        == paint_shell_core::CloseIntent::Close
        && paint_shell_core::save_path(&shell_doc, None) == shell_save;
    check(
        "save path and close guard follow the GH-056 decisions",
        app_data_ok && temp_fallback_ok && guard_before && guard_after,
        &mut passed,
        &mut failed,
    );

    // 20. Keyboard-first flow end to end: shortcut selects the tool, a stroke
    // commits, picks and history actions drive the refresh policy, and the
    // saved result round-trips.
    let mut flow = PaintDocument::new(48, 48).expect("flow doc");
    let mut refreshes = 0;
    if let Some(paint_shell_core::KeyAction::SelectTool(tool)) =
        paint_shell_core::key_action("p", false)
    {
        flow.set_tool(tool);
    }
    flow.set_brush_size(3);
    flow.set_primary(blue());
    if paint_shell_core::refresh_after_pointer_down(flow.begin_stroke(10, 10)) {
        refreshes += 1;
    }
    flow.stroke_to(38, 38);
    flow.end_stroke().expect("flow pencil commits");
    if let Some(paint_shell_core::KeyAction::SelectTool(tool)) =
        paint_shell_core::key_action("i", false)
    {
        flow.set_tool(tool);
    }
    if paint_shell_core::refresh_after_pointer_down(flow.begin_stroke(10, 10)) {
        refreshes += 1;
    }
    if paint_shell_core::refresh_after_key_action(paint_shell_core::KeyAction::Undo) {
        flow.undo().expect("flow undo");
        refreshes += 1;
    }
    if paint_shell_core::refresh_after_key_action(paint_shell_core::KeyAction::Redo) {
        flow.redo().expect("flow redo");
        refreshes += 1;
    }
    if paint_shell_core::refresh_after_key_action(paint_shell_core::KeyAction::SelectTool(
        PaintTool::Pencil,
    )) {
        refreshes += 100;
    }
    if paint_shell_core::refresh_after_key_action(paint_shell_core::KeyAction::BrushSizeDelta(1)) {
        refreshes += 100;
    }
    let flow_path = temp_path("shell_flow.png");
    paint_shell_core::save_document(&mut flow, &flow_path).expect("flow save");
    let flow_reopened = PaintDocument::open(&flow_path).expect("flow reopen");
    check(
        "keyboard-first flow: select, commit, pick, refresh policy, save",
        refreshes == 3
            && flow.tool() == PaintTool::Eyedropper
            && flow.primary() == blue()
            && flow_reopened.pixel(10, 10) == Some(blue()),
        &mut passed,
        &mut failed,
    );

    // 21. Save As prompt decisions (GH-056): a blank name writes nothing, a
    // typed path saves trimmed and becomes the Ctrl+S target, an invalid
    // target fails without losing the document state.
    let mut save_as_doc = PaintDocument::new(32, 24).expect("save-as doc");
    save_as_doc.set_primary(red());
    save_as_doc.begin_stroke(4, 4);
    save_as_doc.stroke_to(12, 12);
    save_as_doc.end_stroke().expect("save-as stroke");
    let blank = paint_shell_core::save_as(&mut save_as_doc, "   ");
    let blank_ok = blank == paint_shell_core::SaveAsOutcome::EmptyPath
        && blank.status_message() == "Save As: enter a file name"
        && save_as_doc.path().is_none()
        && save_as_doc.dirty();
    let save_as_path = temp_path("save_as_typed.png");
    let typed =
        paint_shell_core::save_as(&mut save_as_doc, &format!("  {}  ", save_as_path.display()));
    let typed_ok = typed
        == paint_shell_core::SaveAsOutcome::Saved {
            path: save_as_path.clone(),
        }
        && typed.status_message().starts_with("Saved ")
        && !save_as_doc.dirty()
        && paint_shell_core::save_shortcut(&save_as_doc) == Some(save_as_path.clone())
        && paint_shell_core::suggested_save_name(&save_as_doc)
            == save_as_path.file_name().unwrap().to_str().unwrap();
    let failed_target =
        paint_shell_core::save_as(&mut save_as_doc, std::env::temp_dir().to_str().unwrap());
    let failed_ok = matches!(
        failed_target,
        paint_shell_core::SaveAsOutcome::Failed { .. }
    ) && failed_target.status_message().starts_with("Save failed: ")
        && save_as_doc.path() == Some(save_as_path.as_path());
    check(
        "Save As asks for a name, trims it, records the target, and keeps state on failure",
        blank_ok && typed_ok && failed_ok,
        &mut passed,
        &mut failed,
    );

    // 22. Keyboard map accepts every backend's key names (GH-059): Win32
    // virtual-key codes, GTK GDK names, and Cocoa characters plus the raw
    // Escape control character, and Escape cancels an in-progress stroke.
    let mut cancel_doc = PaintDocument::new(24, 24).expect("cancel doc");
    cancel_doc.set_primary(blue());
    cancel_doc.begin_stroke(6, 6);
    cancel_doc.stroke_to(18, 18);
    let cancel_mapped = paint_shell_core::key_action("U+001B", false)
        == Some(paint_shell_core::KeyAction::CancelStroke)
        && paint_shell_core::key_action("\u{1b}", false)
            == Some(paint_shell_core::KeyAction::CancelStroke)
        && paint_shell_core::key_action("Escape", false)
            == Some(paint_shell_core::KeyAction::CancelStroke);
    let cancel_ok = cancel_mapped
        && cancel_doc.cancel_stroke().is_some()
        && !cancel_doc.stroke_active()
        && painted_count(&cancel_doc, blue()) == 0;
    let win32_keys = paint_shell_core::key_action("U+0050", false)
        == Some(paint_shell_core::KeyAction::SelectTool(PaintTool::Pencil))
        && paint_shell_core::key_action("U+00DB", false)
            == Some(paint_shell_core::KeyAction::BrushSizeDelta(-1))
        && paint_shell_core::key_action("U+00DD", false)
            == Some(paint_shell_core::KeyAction::BrushSizeDelta(1))
        && paint_shell_core::key_action("U+005A", true) == Some(paint_shell_core::KeyAction::Undo);
    let portable_keys = paint_shell_core::key_action("bracketleft", false)
        == Some(paint_shell_core::KeyAction::BrushSizeDelta(-1))
        && paint_shell_core::key_action("bracketright", false)
            == Some(paint_shell_core::KeyAction::BrushSizeDelta(1));
    check(
        "keyboard map accepts Win32, GTK, and Cocoa key names and Esc cancels strokes",
        cancel_ok && win32_keys && portable_keys,
        &mut passed,
        &mut failed,
    );

    // Save shortcuts and prompt cancel keys (GH-056): Ctrl+S saves, Ctrl+
    // Shift+S always asks, and Escape closes the prompt in every spelling.
    let save_keys_ok = paint_shell_core::save_key_action("s", true, false)
        == Some(paint_shell_core::SaveKey::Save)
        && paint_shell_core::save_key_action("U+0053", true, false)
            == Some(paint_shell_core::SaveKey::Save)
        && paint_shell_core::save_key_action("s", true, true)
            == Some(paint_shell_core::SaveKey::SaveAs)
        && paint_shell_core::save_key_action("U+0053", true, true)
            == Some(paint_shell_core::SaveKey::SaveAs)
        && paint_shell_core::save_key_action("s", false, true).is_none();
    let escape_ok = paint_shell_core::is_escape_key("Escape")
        && paint_shell_core::is_escape_key("U+001B")
        && paint_shell_core::is_escape_key("\u{1b}")
        && !paint_shell_core::is_escape_key("e");
    check(
        "save shortcuts and prompt-cancel keys map in every backend spelling",
        save_keys_ok && escape_ok,
        &mut passed,
        &mut failed,
    );

    // 23. Native colour picker (ColorDialog): seeded with the primary
    // colour, an accepted colour becomes the opaque primary, and cancel
    // keeps the current one. The 16 quick swatches stay alongside it.
    {
        use native_gui::backend::mock::MockBackend;
        use native_gui::{ColorDialogData, LoopFlow, Rgba, Ui, UiEvent, WidgetKind};

        let mut ui = Ui::new(MockBackend::default());
        let window = ui
            .create(WidgetKind::Window, Some("Drawing Board"))
            .expect("window");
        let picker = ui
            .create(
                WidgetKind::ColorDialog,
                Some(paint_shell_core::MORE_COLORS_LABEL),
            )
            .expect("color picker");
        ui.attach(window, picker).expect("attach picker");
        let mut doc = PaintDocument::new(8, 8).expect("picker doc");
        doc.set_primary(red());
        let primary = doc.primary();
        ui.set_color_dialog_data(
            picker,
            ColorDialogData::new(Rgba::rgb(primary[0], primary[1], primary[2])),
        )
        .expect("seed picker");
        let seeded = ui
            .widget(picker)
            .and_then(|spec| spec.color_dialog_data.as_ref())
            .map(|data| data.initial)
            == Some(Rgba::rgb(200, 40, 40));

        let pick = |ui: &mut Ui<MockBackend>, doc: &mut PaintDocument, result| {
            ui.backend_mut().inject_color_dialog_result(picker, result);
            ui.activate(picker).expect("open picker");
            ui.dispatch_events_with(|_, event| {
                if let UiEvent::ColorSelected { widget_id, color } = event {
                    if widget_id == picker {
                        let choice = color.map(|color| [color.r, color.g, color.b]);
                        paint_shell_core::apply_color_choice(doc, choice);
                    }
                }
                Ok(LoopFlow::Continue)
            })
            .expect("dispatch picker events");
        };
        pick(&mut ui, &mut doc, Some(Rgba::rgb(12, 200, 99)));
        let accepted = doc.primary() == [12, 200, 99, 255];
        pick(&mut ui, &mut doc, None);
        let cancel_kept = doc.primary() == [12, 200, 99, 255];
        let mut direct = PaintDocument::new(4, 4).expect("direct doc");
        direct.set_primary(blue());
        let direct_ok = !paint_shell_core::apply_color_choice(&mut direct, None)
            && direct.primary() == blue()
            && paint_shell_core::apply_color_choice(&mut direct, Some([1, 2, 3]))
            && direct.primary() == [1, 2, 3, 255];
        check(
            "native color picker is seeded with the primary, sets it on accept, and cancel keeps it",
            seeded
                && accepted
                && cancel_kept
                && direct_ok
                && paint_shell_core::PALETTE.len() == 16,
            &mut passed,
            &mut failed,
        );
    }

    // 24. Drop an image file to open it: the first supported image in a
    // FilesDropped/UrlsDropped payload opens through the normal load path,
    // unsupported drops only report, and a dirty document asks first.
    let drop_png = temp_path("dropped image.png");
    let drop_txt = temp_path("notes.txt");
    {
        use native_gui::backend::mock::MockBackend;
        use native_gui::{LoopFlow, Ui, UiEvent, WidgetKind};

        Rgba8Image::new_filled(21, 13, [10, 120, 230, 255])
            .expect("drop image")
            .save_png(&drop_png)
            .expect("write drop image");
        std::fs::write(&drop_txt, b"not an image").expect("write drop text");

        let mut ui = Ui::new(MockBackend::default());
        let window = ui
            .create(WidgetKind::Window, Some("Drawing Board"))
            .expect("window");
        let canvas = ui.create(WidgetKind::Canvas, None).expect("canvas");
        ui.attach(window, canvas).expect("attach canvas");
        let targets_ok = ui.set_file_drop_target(window, true).is_ok()
            && ui.set_file_drop_target(canvas, true).is_ok();

        let mut doc = PaintDocument::new(8, 8).expect("drop doc");
        let mut notice = String::new();
        let drop = |ui: &mut Ui<MockBackend>,
                    doc: &mut PaintDocument,
                    notice: &mut String,
                    event: UiEvent| {
            ui.backend_mut().push_event(event);
            ui.dispatch_events_with(|_, event| {
                let entries = match event {
                    UiEvent::FilesDropped { paths, .. } => paths,
                    UiEvent::UrlsDropped { urls, .. } => urls,
                    _ => return Ok(LoopFlow::Continue),
                };
                match paint_shell_core::drop_open_choice(&entries) {
                    paint_shell_core::DropOpen::Open(path) => match PaintDocument::open(&path) {
                        Ok(loaded) => *doc = loaded,
                        Err(error) => *notice = format!("Open failed: {error}"),
                    },
                    paint_shell_core::DropOpen::Unsupported(message) => *notice = message,
                }
                Ok(LoopFlow::Continue)
            })
            .expect("dispatch drop");
        };

        // An unsupported file only reports; the document is untouched.
        drop(
            &mut ui,
            &mut doc,
            &mut notice,
            UiEvent::FilesDropped {
                widget_id: canvas,
                paths: vec![drop_txt.display().to_string()],
            },
        );
        let unsupported_ok =
            doc.width() == 8 && notice.starts_with("Cannot open ") && notice.contains("notes.txt");

        // Text first, image second: the first supported image opens.
        drop(
            &mut ui,
            &mut doc,
            &mut notice,
            UiEvent::FilesDropped {
                widget_id: window,
                paths: vec![
                    drop_txt.display().to_string(),
                    drop_png.display().to_string(),
                ],
            },
        );
        let opened_ok = doc.width() == 21 && doc.height() == 13 && !doc.dirty();

        // A percent-encoded file URL (UrlsDropped) opens the same file; a web
        // link does not.
        let url = format!(
            "file://{}",
            drop_png.display().to_string().replace(' ', "%20")
        );
        let url_ok = paint_shell_core::drop_open_choice(&[url])
            == paint_shell_core::DropOpen::Open(drop_png.clone())
            && matches!(
                paint_shell_core::drop_open_choice(&["https://example.com/a.png".to_owned()]),
                paint_shell_core::DropOpen::Unsupported(_)
            );

        // A dirty document takes the unsaved-changes prompt instead of being
        // replaced silently.
        doc.set_primary(red());
        doc.begin_stroke(1, 1);
        doc.stroke_to(5, 5);
        let _ = doc.end_stroke();
        let guard_ok = doc.dirty()
            && paint_shell_core::close_intent(&doc) == paint_shell_core::CloseIntent::Confirm
            && paint_shell_core::discard_for_open_message(&drop_png).contains("dropped image.png");

        check(
            "dropping an image opens it; unsupported drops only report; dirty documents ask first",
            targets_ok && unsupported_ok && opened_ok && url_ok && guard_ok,
            &mut passed,
            &mut failed,
        );
    }

    for path in [
        &drop_png,
        &drop_txt,
        &fixture,
        &edited,
        &jpeg_path,
        &shell_save,
        &flow_path,
        &save_as_path,
    ] {
        let _ = std::fs::remove_file(path);
    }

    println!();
    if failed == 0 {
        println!("mock_drawing_board PASS — {passed} scenarios");
    } else {
        eprintln!(
            "mock_drawing_board FAIL — {failed} of {} scenarios failed",
            passed + failed
        );
        std::process::exit(1);
    }
}

// Extended walkthroughs intentionally run both as the mock executable and unit tests.
fn transform_walkthrough() {
    use paint_core::SelectionRect;
    let mut doc = PaintDocument::new(3, 2).unwrap();
    let source = Rgba8Image::from_pixels(
        3,
        2,
        vec![
            255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 10, 10, 10, 255, 20, 20, 20, 255, 30,
            30, 30, 255,
        ],
    )
    .unwrap();
    doc.import_image(&source).unwrap();
    let original = doc.image().clone();
    doc.rotate(1).unwrap();
    assert_eq!((doc.width(), doc.height()), (2, 3));
    assert_eq!(doc.pixel(1, 0), Some([255, 0, 0, 255]));
    doc.undo().unwrap();
    assert_eq!(doc.image(), &original);
    doc.rotate(2).unwrap();
    assert_eq!(doc.pixel(2, 1), Some([255, 0, 0, 255]));
    doc.undo().unwrap();
    doc.rotate(3).unwrap();
    assert_eq!(doc.pixel(0, 2), Some([255, 0, 0, 255]));
    doc.undo().unwrap();
    paint_shell_core::image_command(&mut doc, 0, "6x4").unwrap();
    assert_eq!((doc.width(), doc.height()), (6, 4));
    doc.undo().unwrap();
    assert_eq!(doc.image(), &original);
    assert!(doc.resize(0, 20).is_err());
    assert!(doc.resize(8193, 20).is_err());
    doc.select_rect(SelectionRect::new(0, 0, 2, 2));
    doc.rotate(1).unwrap();
    assert_eq!(doc.pixel(1, 0), Some([255, 0, 0, 255]));
    doc.undo().unwrap();
    doc.select_rect(SelectionRect::new(1, 0, 2, 2));
    doc.crop().unwrap();
    assert_eq!((doc.width(), doc.height()), (2, 2));
    doc.undo().unwrap();
    assert_eq!(doc.image(), &original);
    doc.deselect();
    assert!(doc.crop().is_err());
}

fn live_text_walkthrough() {
    use native_gui::backend::mock::MockBackend;
    use native_gui::{
        FontDescriptor, FontDialogData, FontEffects, FontWeight, Ui, UiEvent, WidgetKind,
    };
    use paint_core::TextTypography;
    let mut doc = PaintDocument::new(160, 100).unwrap();
    doc.begin_text_insertion(10, 10, TextTypography::default().with_color(red()))
        .unwrap();
    doc.insert_text_str("Hello");
    doc.commit_text_insertion().unwrap();
    assert_eq!(doc.text_objects().len(), 1);
    assert!(doc
        .image()
        .pixels()
        .as_chunks::<4>()
        .0
        .iter()
        .all(|p| *p == WHITE)); // never baked
    assert!(doc.select_text_at(11, 11));
    let history = doc.undo_depth();
    doc.begin_text_drag();
    doc.preview_text_drag(3, 4);
    doc.preview_text_drag(7, 6);
    doc.finish_text_drag();
    assert_eq!(doc.selected_text().unwrap().origin, (20, 20));
    assert_eq!(doc.undo_depth(), history + 1);
    doc.undo().unwrap();
    assert_eq!(doc.text_objects()[0].origin, (10, 10));
    doc.redo().unwrap();
    assert!(doc.select_text_at(21, 21));
    assert!(doc.edit_selected_text());
    for _ in 0..5 {
        doc.delete_text_backspace();
    }
    doc.insert_text_str("Edited");
    doc.commit_text_insertion().unwrap();
    assert_eq!(doc.text_objects()[0].text, "Edited");
    doc.undo().unwrap();
    assert_eq!(doc.text_objects()[0].text, "Hello");
    doc.redo().unwrap();
    assert!(doc.select_text_at(21, 21));
    let mut ui = Ui::new(MockBackend::default());
    let window = ui
        .create(WidgetKind::Window, Some("Drawing Board"))
        .unwrap();
    let dialog = ui.create(WidgetKind::FontDialog, Some("Font…")).unwrap();
    ui.attach(window, dialog).unwrap();
    ui.set_font_dialog_data(
        dialog,
        FontDialogData::new(FontDescriptor::new("Monospace", 16.0)),
    )
    .unwrap();
    let chosen = FontDescriptor::new("Chosen family", 24.0)
        .with_weight(FontWeight::Bold)
        .with_italic(true);
    ui.backend_mut()
        .inject_font_dialog_result(dialog, Some((chosen, FontEffects::default())));
    ui.activate(dialog).unwrap();
    ui.dispatch_events(|event| {
        if let UiEvent::FontSelected {
            selection: Some((font, _)),
            ..
        } = event
        {
            doc.apply_font(&font);
        }
    })
    .unwrap();
    let typo = doc.text_objects()[0].typography.clone();
    assert_eq!(typo.font_family, "Chosen family");
    assert_eq!(typo.font_size, 24);
    assert!(typo.bold && typo.italic);
    ui.backend_mut().inject_font_dialog_result(dialog, None);
    ui.activate(dialog).unwrap();
    ui.dispatch_events(|event| {
        if let UiEvent::FontSelected {
            selection: Some((font, _)),
            ..
        } = event
        {
            doc.apply_font(&font);
        }
    })
    .unwrap();
    assert_eq!(doc.text_objects()[0].typography, typo);
    doc.undo().unwrap();
    assert_eq!(doc.text_objects()[0].typography.font_size, 16);
    assert!(doc.select_text_at(21, 21));
    assert!(doc.delete_selected_text());
    assert!(doc.text_objects().is_empty());
    doc.undo().unwrap();
    assert_eq!(doc.text_objects()[0].text, "Edited");
    doc.set_tool(PaintTool::FloodFill);
    doc.set_primary(blue());
    doc.begin_stroke(0, 0);
    assert_eq!(doc.image().pixel(0, 0), Some(blue()));
    assert_eq!(doc.text_objects()[0].text, "Edited");
    assert!(doc
        .composited_image()
        .pixels()
        .as_chunks::<4>()
        .0
        .iter()
        .any(|p| *p == red()));
    assert!(doc.select_text_at(21, 21));
    doc.move_selected_text(2, 3);
    doc.resize(320, 200).unwrap();
    assert_eq!(doc.text_objects()[0].origin, (44, 46));
    doc.undo().unwrap();
    assert_eq!(doc.text_objects()[0].origin, (22, 23));
    let before_rotation = doc.composited_image();
    doc.deselect();
    doc.rotate(1).unwrap();
    let raw = image::RgbaImage::from_raw(
        before_rotation.width(),
        before_rotation.height(),
        before_rotation.pixels().to_vec(),
    )
    .unwrap();
    assert_eq!(
        doc.composited_image().pixels(),
        image::imageops::rotate90(&raw).as_raw()
    );
    assert_eq!(doc.text_objects()[0].quarter_turns, 1);
    doc.undo().unwrap();
    assert_eq!(doc.composited_image(), before_rotation);
    assert!(doc.select_text_at(23, 24));
    doc.edit_selected_text();
    doc.insert_text_str("!");
    doc.cancel_text_insertion();
    assert_eq!(doc.text_objects()[0].text, "Edited");
}

fn alpha_io_walkthrough() {
    use paint_core::{TextTypography, TRANSPARENT};
    let mut doc = PaintDocument::new_transparent(32, 24).unwrap();
    doc.set_tool(PaintTool::FloodFill);
    doc.set_primary([100, 50, 200, 128]);
    doc.begin_stroke(0, 0);
    assert_eq!(doc.pixel(0, 0), Some([100, 50, 200, 128]));
    doc.set_primary(TRANSPARENT);
    doc.begin_stroke(0, 0);
    assert_eq!(doc.pixel(0, 0), Some(TRANSPARENT));
    doc.undo().unwrap();
    doc.set_tool(PaintTool::Eraser);
    doc.begin_stroke(3, 3);
    doc.end_stroke();
    assert_eq!(doc.pixel(3, 3), Some(TRANSPARENT));
    let saved = temp_path("alpha.png");
    let output = temp_path("export.png");
    let jpeg = temp_path("export.jpg");
    doc.save_png(&saved).unwrap();
    assert_eq!(
        PaintDocument::open(&saved).unwrap().pixel(0, 0),
        Some([100, 50, 200, 128])
    );
    let before = doc.image().clone();
    let stamp = Rgba8Image::new_filled(2, 2, [200, 0, 0, 128]).unwrap();
    doc.import_image(&stamp).unwrap();
    assert_ne!(doc.image(), &before);
    doc.undo().unwrap();
    assert_eq!(doc.image(), &before);
    doc.redo().unwrap();
    assert_eq!(doc.path(), Some(saved.as_path()));
    doc.begin_text_insertion(4, 4, TextTypography::default().with_color(red()))
        .unwrap();
    doc.insert_text_str("A");
    doc.commit_text_insertion().unwrap();
    let path = doc.path().map(|p| p.to_path_buf());
    let dirty = doc.dirty();
    paint_shell_core::image_command(&mut doc, 2, output.to_str().unwrap()).unwrap();
    assert_eq!(doc.path(), path.as_deref());
    assert_eq!(doc.dirty(), dirty);
    let reopened = PaintDocument::open(&output).unwrap();
    assert_eq!(reopened.image(), &doc.composited_image());
    assert!(reopened.text_objects().is_empty());
    doc.clear_transparent().unwrap();
    assert_eq!(doc.pixel(10, 10), Some(TRANSPARENT));
    assert!(doc.text_objects().is_empty());
    doc.export(&jpeg).unwrap();
    let jpg = PaintDocument::open(&jpeg).unwrap();
    assert!(jpg.pixel(10, 10).unwrap()[..3].iter().all(|v| *v >= 250));
    doc.undo().unwrap();
    assert_eq!(doc.text_objects().len(), 1);
    let mut empty = PaintDocument::new_transparent(32, 24).unwrap();
    empty.resize(64, 48).unwrap();
    assert_eq!(empty.image().pixel(6, 6), Some(TRANSPARENT));
    let mut transparent = Rgba8Image::new_filled(1, 1, TRANSPARENT).unwrap();
    transparent.blend_pixels(&[255, 0, 0, 128], 1, 1, 0, 0);
    assert_eq!(transparent.pixel(0, 0), Some([255, 0, 0, 128]));
    for p in [saved, output, jpeg] {
        let _ = std::fs::remove_file(p);
    }
}

#[cfg(test)]
mod extended_tests {
    #[test]
    fn image_transform_walkthrough() {
        super::transform_walkthrough();
    }
    #[test]
    fn editable_text_and_font_accept_cancel() {
        super::live_text_walkthrough();
    }
    #[test]
    fn transparency_and_image_io() {
        super::alpha_io_walkthrough();
    }
}
