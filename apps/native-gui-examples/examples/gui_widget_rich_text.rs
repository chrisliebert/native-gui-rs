//! RichText widget example: a styled document with a Format menu and an
//! art-provider toolbar that styles the current selection.

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
#[path = "common/platform_backend.rs"]
mod platform_backend;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
#[path = "common/rich_text_demo.rs"]
mod rich_text_demo;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
mod app {
    use super::{platform_backend, rich_text_demo};
    use native_gui::{
        ContainerDirection, GuiResult, IconRole, LoopFlow, TextRun, TextStyle, ToolId, ToolSpec,
        ToolbarItem, Ui, UiEvent, WidgetKind,
    };

    const TOOL_BOLD: ToolId = ToolId(1);
    const TOOL_ITALIC: ToolId = ToolId(2);
    const TOOL_STRIKE: ToolId = ToolId(3);
    const TOOL_RESET: ToolId = ToolId(10);

    fn toolbar_items() -> Vec<ToolbarItem> {
        vec![
            ToolbarItem::Tool(
                ToolSpec::new(TOOL_BOLD, "Bold")
                    .with_icon(IconRole::FormatBold)
                    .with_tooltip("Make the selection bold"),
            ),
            ToolbarItem::Tool(
                ToolSpec::new(TOOL_ITALIC, "Italic")
                    .with_icon(IconRole::FormatItalic)
                    .with_tooltip("Make the selection italic"),
            ),
            ToolbarItem::Tool(
                ToolSpec::new(TOOL_STRIKE, "Strikethrough")
                    .with_icon(IconRole::FormatStrikethrough)
                    .with_tooltip("Strike through the selection"),
            ),
            ToolbarItem::Separator,
            ToolbarItem::Tool(
                ToolSpec::new(TOOL_RESET, "Reset")
                    .with_icon(IconRole::Undo)
                    .with_tooltip("Put the original styling back"),
            ),
        ]
    }

    enum Action {
        Style(TextStyle, &'static str),
        Reset,
        Quit,
    }

    pub fn run() {
        let backend =
            platform_backend::make_backend("NativeGuiRsRichTextWidget").expect("create backend");
        let mut ui = Ui::new(backend);

        let window = ui
            .create(WidgetKind::Window, Some("RichText widget example"))
            .expect("window should be created");
        let column = ui
            .create(WidgetKind::Container, None)
            .expect("container should be created");
        ui.set_container_direction(column, ContainerDirection::Vertical)
            .expect("vertical column");
        ui.set_container_gap(column, 8).expect("column gap");
        ui.set_container_padding(column, 12)
            .expect("column padding");

        let toolbar = ui
            .create_with(WidgetKind::Toolbar, |spec| {
                spec.text = Some("Format".to_owned());
                spec.toolbar_items = toolbar_items();
            })
            .expect("toolbar should be created");
        let editor = ui
            .create(WidgetKind::RichText, Some(rich_text_demo::DOCUMENT))
            .expect("rich text should be created");
        ui.set_accessible_name(editor, "Release notes")
            .expect("name editor");
        ui.set_flex_grow(editor, 1.0).expect("editor grows");
        let status = ui
            .create(WidgetKind::Label, Some("Select text to style it."))
            .expect("status label should be created");

        ui.attach(window, column).expect("attach column");
        ui.attach(column, toolbar).expect("attach toolbar");
        ui.attach(column, editor).expect("attach editor");
        ui.attach(column, status).expect("attach status");

        let mut runs = rich_text_demo::initial_runs();
        ui.set_rich_text_runs(editor, &runs)
            .expect("initial styling");

        native_gui::menu! { ui => window:
            _file "File" {
                quit "Quit" @ "Ctrl+Q",
            },
            _format "Format" {
                bold "Bold" @ "Ctrl+B",
                italic "Italic" @ "Ctrl+I",
                strike "Strikethrough",
                reset "Reset Formatting",
            },
        }

        ui.set_layout_root(window).expect("layout root");
        ui.set_size(window, 640, 420).expect("window size");
        ui.show(window).expect("show window");
        // Start with a caret at the top rather than the whole document
        // selected, which is what a focused edit control gets by default on
        // some platforms.
        let _ = ui.focus(editor);
        let _ = ui.set_text_selection(editor, 0, 0);

        // A capture or smoke runner can bound this run with
        // NATIVE_GUI_WIDGET_RICH_TEXT_AUTOCLOSE_MS (or the shared
        // NATIVE_GUI_EXAMPLE_AUTOCLOSE_MS).
        let autoclose = platform_backend::Autoclose::from_env();
        platform_backend::run_until_closed_with(
            &mut ui,
            &autoclose,
            |ui, event| -> GuiResult<LoopFlow> {
                let bold_style = (TextStyle::new().bold(true), "bold");
                let italic_style = (TextStyle::new().italic(true), "italic");
                let strike_style = (TextStyle::new().strikethrough(true), "struck through");
                let action = match &event {
                    UiEvent::ToolActivated { widget_id, tool_id } if *widget_id == toolbar => {
                        match *tool_id {
                            TOOL_BOLD => Some(Action::Style(bold_style.0, bold_style.1)),
                            TOOL_ITALIC => Some(Action::Style(italic_style.0, italic_style.1)),
                            TOOL_STRIKE => Some(Action::Style(strike_style.0, strike_style.1)),
                            TOOL_RESET => Some(Action::Reset),
                            _ => None,
                        }
                    }
                    UiEvent::MenuItemSelected { item_id, .. } => {
                        let item = *item_id;
                        if item == bold {
                            Some(Action::Style(bold_style.0, bold_style.1))
                        } else if item == italic {
                            Some(Action::Style(italic_style.0, italic_style.1))
                        } else if item == strike {
                            Some(Action::Style(strike_style.0, strike_style.1))
                        } else if item == reset {
                            Some(Action::Reset)
                        } else if item == quit {
                            Some(Action::Quit)
                        } else {
                            None
                        }
                    }
                    _ => None,
                };
                match action {
                    Some(Action::Style(style, name)) => {
                        let (start, end) = ui.text_selection(editor)?;
                        if start == end {
                            ui.set_text(status, "Select some text first.")?;
                        } else {
                            runs.push(TextRun::new(start..end, style));
                            ui.set_rich_text_runs(editor, &runs)?;
                            ui.set_text(
                                status,
                                &format!("Made {} characters {name}.", end - start),
                            )?;
                        }
                    }
                    Some(Action::Reset) => {
                        runs = rich_text_demo::initial_runs();
                        ui.set_rich_text_runs(editor, &runs)?;
                        ui.set_text(status, "Original styling restored.")?;
                    }
                    Some(Action::Quit) => return Ok(LoopFlow::Exit),
                    None => {}
                }
                Ok(LoopFlow::Continue)
            },
        )
        .expect("event loop should run");
    }
}

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
fn main() {
    app::run();
}

#[cfg(not(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
)))]
fn main() {
    eprintln!("This example requires a supported backend: --features gtk-backend, windows-backend, cocoa-backend, web-backend, or tui-backend.");
}
