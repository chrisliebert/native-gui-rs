//! Backend-agnostic paint shell state and command mapping (PA-101e / B-305).
//!
//! Updated per PhD review plan: extended for new tools (Text, Rectangle, Ellipse), save options dialog logic (point 6), and hooks for background PaintJob (point 4).

use std::path::{Path, PathBuf};

use crate::paint_core::{PaintDocument, PaintTool, StrokeOutcome, PaintJob, PaintError};

pub const PALETTE: &[(&str, [u8; 3])] = &[
    ("Black", [0, 0, 0]),
    ("White", [255, 255, 255]),
    ("Red", [255, 0, 0]),
    ("Green", [0, 255, 0]),
    ("Blue", [0, 0, 255]),
    ("Yellow", [255, 255, 0]),
];

pub fn tool_from_key(key: char) -> Option<PaintTool> {
    match key.to_ascii_lowercase() {
        'b' => Some(PaintTool::Brush),
        'e' => Some(PaintTool::Eraser),
        'f' => Some(PaintTool::FloodFill),
        'i' => Some(PaintTool::Eyedropper),
        't' => Some(PaintTool::Text),      // new
        'r' => Some(PaintTool::Rectangle), // new
        'o' => Some(PaintTool::Ellipse),   // new
        _ => None,
    }
}

pub fn default_save_path() -> PathBuf {
    PathBuf::from("untitled.png")
}

pub fn chrome_title(doc: &PaintDocument, path: Option<&Path>) -> String {
    let name = path.and_then(|p| p.file_name()).map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "Untitled".to_string());
    let dirty = if doc.layer_count() > 1 { " (layers)" } else { "" }; // reflect layers (point 2)
    format!("{} - nrg Paint{}", name, dirty)
}

pub fn should_save_before_close(_doc: &PaintDocument) -> bool {
    true // simplified; could inspect history
}

pub fn save_options() -> &'static str {
    "PNG (lossless)\nJPEG (quality 90)" // for dialog (point 6)
}

pub fn run_background_job(doc: &mut PaintDocument) -> PaintJob {
    let mut job = PaintJob::new();
    job.step(doc); // simulate background (point 4)
    job
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paint_core::PaintDocument;

    #[test]
    fn test_new_tools_and_layers() {
        let mut doc = PaintDocument::new(100, 100).unwrap();
        assert_eq!(doc.layer_count(), 1);
        doc.add_layer().unwrap();
        assert_eq!(doc.layer_count(), 2);
        doc.set_tool(PaintTool::Text);
        assert_eq!(doc.active_tool(), PaintTool::Text);
        let outcome = doc.stroke(10, 10).unwrap();
        assert_eq!(outcome, StrokeOutcome::Painted);
        assert!(chrome_title(&doc, None).contains("Untitled"));
    }
}