//! Shared sample documents for the StyledText examples.

use native_gui::{Color, StyledDocument, TextStyle};

/// A short Rust program with an unused variable to flag.
pub const RUST_SAMPLE: &str = r#"// A tiny inventory report.
#[derive(Debug, Clone)]
struct Item {
    name: &'static str,
    count: u32,
}

fn main() {
    let items = vec![
        Item { name: "bolts", count: 120 },
        Item { name: "nuts", count: 75 },
    ];
    let unused = 3.5;
    for item in &items {
        println!("{:>8}: {}", item.name, item.count);
    }
}
"#;

/// The same inventory as JSON.
#[allow(dead_code)]
pub const JSON_SAMPLE: &str = r#"{
  "report": "inventory",
  "items": [
    { "name": "bolts", "count": 120, "checked": true },
    { "name": "nuts", "count": 75, "checked": false }
  ],
  "notes": null
}
"#;

/// Background of the highlighted line.
pub const MARKER_BAND: Color = Color::rgb(0xff, 0xf1, 0xb8);

/// Adds the demo annotations: a band on the `for` loop line and a red
/// underline on `unused`, the way a build tool would flag a warning.
pub fn annotate(document: &mut StyledDocument) {
    if let Some(found) = document.find("for item", 0, Default::default()) {
        let line = document.line_of(found.start);
        let _ = document.add_marker(line, MARKER_BAND);
    }
    if let Some(found) = document.find(
        "unused",
        0,
        native_gui::FindOptions {
            whole_word: true,
            ..Default::default()
        },
    ) {
        let _ = document.add_indicator(
            found,
            TextStyle::new()
                .underline(true)
                .fg_color(Color::rgb(0xc8, 0x1e, 0x1e)),
        );
    }
}
