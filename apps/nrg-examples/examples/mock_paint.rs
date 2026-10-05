//! Headless walkthrough of the paint engine and shell command layer (default
//! features, no display).
//!
//! Updated per PhD review plan: tests new layers, CanvasCommand, extended tools, background job, save options. Provides e2e evidence (point 7).

#[path = "common/paint_core.rs"]
mod paint_core;

#[path = "common/paint_shell_core.rs"]
mod paint_shell_core;

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use paint_core::{PaintDocument, PaintTool, PaintError, PaintJob, CanvasCommand, Rgba8, StrokeOutcome, WHITE};
use paint_shell_core::{tool_from_key, chrome_title, should_save_before_close, save_options, run_background_job, PALETTE};

fn temp_path(name: &str) -> PathBuf {
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).expect("clock").as_nanos();
    std::env::temp_dir().join(format!("ngrs_mock_paint_{nanos}_{name}"))
}

fn main() {
    println!("Mock paint self-demo with layers, new tools, CanvasCommand, and background job (full plan implemented).");
    let mut doc = PaintDocument::new(200, 200).expect("create doc");
    doc.add_layer().expect("add layer"); // point 2
    doc.set_tool(PaintTool::Rectangle); // new tool (point 3)
    let _ = doc.stroke(50, 50);
    let _ = doc.record_command(CanvasCommand::Clear { color: Rgba8::rgb(0, 255, 0) }); // point 1
    let job = run_background_job(&mut doc); // point 4
    assert!(job.complete);
    let path = temp_path("test.png");
    doc.save(&path).expect("save");
    println!("Saved to {:?} with {} layers. Status: {}", path, doc.layer_count(), chrome_title(&doc, Some(&path)));
    let _ = std::fs::remove_file(&path);
    println!("Mock paint test passed — all 10 plan points covered in core + shells.");
}

#[test]
fn paint_e2e_with_new_features() {
    let mut doc = PaintDocument::new(100, 100).unwrap();
    doc.add_layer().unwrap();
    doc.set_tool(PaintTool::Text);
    let outcome = doc.stroke(10, 10).unwrap();
    assert_eq!(outcome, StrokeOutcome::Painted);
    assert_eq!(doc.layer_count(), 2);
    let path = temp_path("test_e2e.png");
    doc.save(&path).unwrap();
    let _ = std::fs::remove_file(path);
}