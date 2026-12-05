//! Headless StyledText walkthrough on the Mock backend: styles a Rust
//! sample, simulates typing, and checks the events, history and
//! annotations.

#[path = "common/styled_text_demo.rs"]
mod styled_text_demo;

use native_gui::backend::mock::MockBackend;
use native_gui::{FindOptions, RustLexer, Ui, UiEvent, WidgetKind};

fn drain(ui: &mut Ui<MockBackend>) -> Vec<UiEvent> {
    std::iter::from_fn(|| ui.poll_event().expect("poll")).collect()
}

fn main() {
    let mut ui = Ui::new(MockBackend::default());
    let window = ui
        .create(WidgetKind::Window, Some("StyledText widget example"))
        .expect("window");
    let editor = ui
        .create_styled_text(styled_text_demo::RUST_SAMPLE)
        .expect("styled text");
    ui.set_styled_text_lexer(editor, Box::new(RustLexer))
        .expect("lexer");
    ui.update_styled_text(editor, styled_text_demo::annotate)
        .expect("annotations");
    ui.attach(window, editor).expect("attach editor");
    ui.show(window).expect("show");

    // The user types a character at the end of the first line.
    let typed = styled_text_demo::RUST_SAMPLE.replacen("report.", "report!", 1);
    ui.backend_mut().push_event(UiEvent::TextChanged {
        widget_id: editor,
        text: typed.clone(),
    });
    let events = drain(&mut ui);
    assert!(events.iter().any(
        |event| matches!(event, UiEvent::StyledTextModified { inserted, .. } if inserted == "!")
    ));
    assert!(events.iter().any(|event| matches!(
        event,
        UiEvent::StyledTextSavePointChanged { dirty: true, .. }
    )));
    assert_eq!(ui.styled_text(editor).expect("document").text(), typed);

    // Undo brings back the saved text in the widget.
    assert!(ui.styled_text_undo(editor).expect("undo"));
    assert_eq!(
        ui.text(editor).expect("text"),
        styled_text_demo::RUST_SAMPLE
    );

    // Find selects the next match.
    let found = ui
        .styled_text_find(editor, "items", FindOptions::default())
        .expect("find")
        .expect("a match");

    let document = ui.styled_text(editor).expect("document");
    let keyword_bold = document
        .style_at(
            document
                .find("fn", 0, FindOptions::default())
                .expect("fn")
                .start,
        )
        .bold;
    assert!(keyword_bold, "keywords are bold");
    println!(
        "StyledText example: {} lines, {} styled runs, first \"items\" at {:?}, dirty: {}",
        document.line_count(),
        document.runs().len(),
        document.line_column(found.start),
        document.is_dirty()
    );
}
