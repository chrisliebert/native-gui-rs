//! StyledText contract on the native backends.
//!
//! The editor is a native rich text control with a shared document model,
//! so this suite checks what only a real toolkit can show: the document's
//! text and styling reach the control, native typing through the E2E driver
//! comes back as `StyledTextModified` and is restyled, undo through the
//! document restores the native text, read-only documents revert typing,
//! and the window renders. It runs the same body on GTK4, Win32, Cocoa and
//! (always) Mock.
//!
//! The target uses `harness = false` because AppKit must run on the main
//! thread. Set `NATIVE_GUI_STYLED_TEXT_SHOT_DIR` to save a PNG of the
//! rendered window.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use native_gui::e2e::{
    Capability, CaptureTarget, Driver, E2eBackend, Locator, Operation, WaitOptions,
};
use native_gui::{
    Color, ContainerDirection, LoopFlow, RustLexer, TextStyle, Ui, UiEvent, WidgetId, WidgetKind,
};

const SUITE_NAME: &str = "styled_text_native";

const SOURCE: &str =
    "// Greeting\nfn main() {\n    let name = \"world\";\n    println!(\"hello {name}\");\n}\n";

fn supported<B: E2eBackend, H>(
    driver: &Driver<B, H>,
    widget: WidgetId,
    operation: Operation,
) -> bool {
    let element = driver.expect_one(&Locator::id(widget)).unwrap();
    matches!(
        driver.capability(&element, operation),
        Ok(Capability::Supported { .. })
    )
}

/// Runs the contract against `ui` and returns the input paths it exercised.
fn run_contract<B: E2eBackend>(mut ui: Ui<B>, platform: &str) -> Vec<&'static str> {
    let window = ui
        .create(WidgetKind::Window, Some("StyledText contract"))
        .unwrap();
    let editor = ui.create_styled_text(SOURCE).unwrap();
    ui.set_styled_text_lexer(editor, Box::new(RustLexer))
        .unwrap();
    // A vertical column stretches the editor across the window, as a real
    // app would lay it out.
    let column = ui.create(WidgetKind::Container, None).unwrap();
    ui.set_container_direction(column, ContainerDirection::Vertical)
        .unwrap();
    ui.attach(window, column).unwrap();
    ui.set_flex_grow(column, 1.0).unwrap();
    ui.attach(column, editor).unwrap();
    ui.set_flex_grow(editor, 1.0).unwrap();
    ui.set_layout_root(window).unwrap();
    ui.set_size(window, 520, 300).unwrap();
    ui.compute_layout(window, 520.0, 300.0).unwrap();
    ui.show(window).unwrap();

    assert_eq!(ui.widget(editor).unwrap().kind, WidgetKind::RichText);
    assert_eq!(ui.text(editor).unwrap(), SOURCE);
    let document = ui.styled_text(editor).unwrap();
    assert!(document.style_at(0).italic, "{platform}: comment styled");
    assert!(document.style_at(12).bold, "{platform}: keyword styled");

    let events = Rc::new(RefCell::new(Vec::new()));
    let seen = Rc::clone(&events);
    let mut driver = Driver::new(ui, move |_ui: &mut Ui<B>, event: UiEvent| {
        seen.borrow_mut().push(event);
        Ok(LoopFlow::Continue)
    });
    driver.pump().unwrap();
    let wait = WaitOptions::new(Duration::from_secs(3));
    let mut exercised = Vec::new();

    if supported(&driver, editor, Operation::Text) {
        let element = driver.expect_one(&Locator::id(editor)).unwrap();
        assert_eq!(
            element.text(&driver).unwrap(),
            SOURCE,
            "{platform}: native text matches the document"
        );
        exercised.push("readback");
    }

    let modified = |events: &Rc<RefCell<Vec<UiEvent>>>| {
        events
            .borrow()
            .iter()
            .any(|event| matches!(event, UiEvent::StyledTextModified { .. }))
    };

    // Native typing at the end of the first line becomes a document edit
    // and is restyled as part of the comment.
    if supported(&driver, editor, Operation::TypeText) {
        let end_of_comment = "// Greeting".chars().count();
        driver.ui_mut().focus(editor).unwrap();
        driver
            .ui_mut()
            .set_text_selection(editor, end_of_comment, end_of_comment)
            .unwrap();
        let element = driver.expect_one(&Locator::id(editor)).unwrap();
        element.type_text(&mut driver, " again").unwrap();
        driver
            .wait_until(wait, |_| Ok(modified(&events)))
            .unwrap_or_else(|e| panic!("{platform}: typing not reported: {e}"));
        let expected = SOURCE.replacen("// Greeting", "// Greeting again", 1);
        let document = driver.ui().styled_text(editor).unwrap();
        assert_eq!(
            document.text(),
            expected,
            "{platform}: document follows typing"
        );
        assert!(document.is_dirty());
        assert!(
            document.style_at(end_of_comment + 3).italic,
            "{platform}: typed text is restyled as comment"
        );
        assert!(events.borrow().iter().any(|event| matches!(
            event,
            UiEvent::StyledTextSavePointChanged { dirty: true, .. }
        )));

        // Undo through the document restores the native text.
        let mut steps = 0;
        while driver.ui().styled_text(editor).unwrap().text() != SOURCE && steps < 16 {
            assert!(driver.ui_mut().styled_text_undo(editor).unwrap());
            steps += 1;
        }
        driver.pump().unwrap();
        assert_eq!(driver.ui().styled_text(editor).unwrap().text(), SOURCE);
        if supported(&driver, editor, Operation::Text) {
            let element = driver.expect_one(&Locator::id(editor)).unwrap();
            assert_eq!(
                element.text(&driver).unwrap(),
                SOURCE,
                "{platform}: undo restores"
            );
        }
        exercised.push("typing");

        // A read-only document reverts typing.
        driver
            .ui_mut()
            .update_styled_text(editor, |document| document.set_read_only(true))
            .unwrap();
        events.borrow_mut().clear();
        driver.ui_mut().set_text_selection(editor, 0, 0).unwrap();
        let element = driver.expect_one(&Locator::id(editor)).unwrap();
        element.type_text(&mut driver, "X").unwrap();
        driver
            .wait_until(wait, |driver| {
                Ok(driver
                    .ui()
                    .text(editor)
                    .map(|text| text == SOURCE)
                    .unwrap_or(false)
                    && events
                        .borrow()
                        .iter()
                        .any(|event| matches!(event, UiEvent::TextChanged { .. })))
            })
            .unwrap_or_else(|e| panic!("{platform}: read-only edit not reverted: {e}"));
        driver.pump().unwrap();
        assert!(!modified(&events), "{platform}: no edit reported");
        if supported(&driver, editor, Operation::Text) {
            let element = driver.expect_one(&Locator::id(editor)).unwrap();
            assert_eq!(
                element.text(&driver).unwrap(),
                SOURCE,
                "{platform}: reverted natively"
            );
        }
        driver
            .ui_mut()
            .update_styled_text(editor, |document| document.set_read_only(false))
            .unwrap();
        exercised.push("read-only");
    }

    // Programmatic edits, a marker and an indicator: silent, and the native
    // text follows.
    events.borrow_mut().clear();
    let line_two = driver
        .ui_mut()
        .update_styled_text(editor, |document| {
            document.append("// end\n").unwrap();
            document
                .add_marker(2, Color::rgb(0xff, 0xf1, 0xb8))
                .unwrap();
            let world = document.find("world", 0, Default::default()).unwrap();
            document
                .add_indicator(
                    world,
                    TextStyle::new()
                        .underline(true)
                        .fg_color(Color::rgb(0xd0, 0x20, 0x20)),
                )
                .unwrap();
            document.line_start(2).unwrap()
        })
        .unwrap();
    driver.pump().unwrap();
    let with_end = format!("{SOURCE}// end\n");
    assert_eq!(driver.ui().text(editor).unwrap(), with_end);
    if supported(&driver, editor, Operation::Text) {
        let element = driver.expect_one(&Locator::id(editor)).unwrap();
        assert_eq!(
            element.text(&driver).unwrap(),
            with_end,
            "{platform}: append shown"
        );
    }
    let document = driver.ui().styled_text(editor).unwrap();
    assert!(document.style_at(line_two + 1).bg_color.is_some());
    let world = document.find("world", 0, Default::default()).unwrap();
    assert!(document.style_at(world.start).underline);
    assert!(
        !modified(&events),
        "{platform}: programmatic edits are silent"
    );

    if let Ok(dir) = std::env::var("NATIVE_GUI_STYLED_TEXT_SHOT_DIR") {
        // Give the toolkit a few frames to lay out and paint the restyled text.
        for _ in 0..20 {
            driver.pump().unwrap();
            std::thread::sleep(Duration::from_millis(25));
        }
        let shot = driver
            .screenshot(CaptureTarget::Window(window))
            .unwrap_or_else(|e| panic!("{platform}: window capture failed: {e}"));
        assert!(shot.width() > 0 && shot.height() > 0);
        std::fs::create_dir_all(&dir).unwrap();
        let path = std::path::Path::new(&dir).join(format!("styled_text_{platform}.png"));
        shot.save_png(&path).unwrap();
        println!("saved {}", path.display());
    }

    driver.ui_mut().remove(window).unwrap();
    assert!(driver.ui().styled_text(editor).is_err());
    exercised
}

fn run_suite() {
    let mock = run_contract(
        Ui::new(native_gui::backend::mock::MockBackend::default()),
        "mock",
    );
    println!("mock: exercised {mock:?}");

    #[cfg(all(target_os = "linux", feature = "gtk-backend"))]
    {
        gtk4::init().expect("GTK display");
        let backend =
            native_gui::backend::linux_gtk::GtkBackend::new("com.native_gui.tests.styled_text");
        let paths = run_contract(Ui::new(backend), "gtk");
        println!("gtk: exercised {paths:?}");
        assert!(paths.contains(&"typing"), "GTK drives typing natively");
    }
    #[cfg(all(target_os = "windows", feature = "windows-backend"))]
    {
        let backend =
            native_gui::backend::windows_win32::Win32Backend::new("native_gui.tests.styled_text")
                .expect("Win32 backend");
        let paths = run_contract(Ui::new(backend), "win32");
        println!("win32: exercised {paths:?}");
        assert!(paths.contains(&"typing"), "Win32 drives typing natively");
    }
    #[cfg(all(target_os = "macos", feature = "cocoa-backend"))]
    {
        let backend = native_gui::backend::macos_cocoa::MacosBackend::new().expect("Cocoa backend");
        let paths = run_contract(Ui::new(backend), "cocoa");
        println!("cocoa: exercised {paths:?}");
        assert!(paths.contains(&"typing"), "Cocoa drives typing natively");
    }
    println!("test {SUITE_NAME} ... ok");
}

fn main() {
    // Minimal libtest protocol for this `harness = false` target, so
    // `cargo nextest` can list it and filters keep working.
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|arg| arg == "--list") {
        if !args.iter().any(|arg| arg == "--ignored") {
            println!("{SUITE_NAME}: test");
        }
        return;
    }
    let exact = args.iter().any(|arg| arg == "--exact");
    let filters: Vec<&String> = args.iter().filter(|arg| !arg.starts_with('-')).collect();
    let selected = filters.is_empty()
        || filters.iter().any(|filter| {
            if exact {
                filter.as_str() == SUITE_NAME
            } else {
                SUITE_NAME.contains(filter.as_str())
            }
        });
    if selected {
        run_suite();
    }
}
