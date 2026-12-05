//! Document and styling shared by `gui_widget_rich_text` and
//! `mock_widget_rich_text`.

use native_gui::{Color, TextRun, TextStyle};

/// The sample document. It is plain ASCII, so byte offsets (used by
/// `TextRun`) and character offsets (used by the selection) agree.
pub const DOCUMENT: &str = "Release notes\n\
\n\
This build adds bold, italic and underlined text, inline links such as the \
project site, and highlighted phrases.\n\
\n\
Select some text, then use the toolbar or the Format menu to style it. \
Reset Formatting puts the original styling back.\n";

/// Returns the byte range of the first `needle` in the document.
pub fn range_of(needle: &str) -> std::ops::Range<usize> {
    let start = DOCUMENT
        .find(needle)
        .expect("sample text contains the phrase");
    start..start + needle.len()
}

/// The document's initial styling: a heading and one run per feature named
/// in the text.
pub fn initial_runs() -> Vec<TextRun> {
    vec![
        TextRun::new(
            range_of("Release notes"),
            TextStyle::new().bold(true).scale(1.4),
        ),
        TextRun::new(range_of("bold"), TextStyle::new().bold(true)),
        TextRun::new(range_of("italic"), TextStyle::new().italic(true)),
        TextRun::new(range_of("underlined"), TextStyle::new().underline(true)),
        TextRun::new(
            range_of("project site"),
            TextStyle::new()
                .link("https://example.com/")
                .underline(true)
                .fg_color(Color::rgb(0x1a, 0x5f, 0xb4)),
        ),
        TextRun::new(
            range_of("highlighted phrases"),
            TextStyle::new().bg_color(Color::rgb(0xff, 0xf1, 0xb8)),
        ),
    ]
}
