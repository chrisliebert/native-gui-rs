//! Headless twin of `gui_widget_rich_text`: builds the same document on the
//! Mock backend and styles a selection the way the toolbar does.

#[path = "common/rich_text_demo.rs"]
mod rich_text_demo;

use native_gui::backend::mock::MockBackend;
use native_gui::{TextRun, TextStyle, Ui, WidgetKind};

fn main() {
    let mut ui = Ui::new(MockBackend::default());
    let window = ui
        .create(WidgetKind::Window, Some("RichText widget example"))
        .expect("window should be created");
    let editor = ui
        .create(WidgetKind::RichText, Some(rich_text_demo::DOCUMENT))
        .expect("rich text should be created");
    ui.attach(window, editor).expect("attach editor");

    let mut runs = rich_text_demo::initial_runs();
    ui.set_rich_text_runs(editor, &runs)
        .expect("initial styling");

    let target = rich_text_demo::range_of("inline links");
    // Stand in for the user dragging across the phrase.
    ui.backend_mut()
        .user_text_selections
        .insert(editor, (target.start, target.end));
    let (start, end) = ui.text_selection(editor).expect("selection");
    runs.push(TextRun::new(start..end, TextStyle::new().italic(true)));
    ui.set_rich_text_runs(editor, &runs)
        .expect("style the selection");
    ui.show(window).expect("window should be shown");

    println!(
        "RichText example: {} styled runs over {} characters",
        runs.len(),
        rich_text_demo::DOCUMENT.len()
    );
}
