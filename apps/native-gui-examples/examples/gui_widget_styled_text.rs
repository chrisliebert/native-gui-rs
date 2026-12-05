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
#[path = "common/styled_text_demo.rs"]
mod styled_text_demo;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
use native_gui::{
    builtin_lexer, Backend, ContainerDirection, FindOptions, GuiResult, IconRole, LoopFlow, ToolId,
    ToolSpec, ToolbarItem, Ui, UiEvent, WidgetId, WidgetKind,
};

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
const TOOL_UNDO: ToolId = ToolId(1);
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
const TOOL_REDO: ToolId = ToolId(2);
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
const TOOL_FIND: ToolId = ToolId(3);
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
const TOOL_INDENT: ToolId = ToolId(4);

/// Editing tools with art-provider icons.
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
fn toolbar_items() -> Vec<ToolbarItem> {
    vec![
        ToolbarItem::Tool(
            ToolSpec::new(TOOL_UNDO, "Undo")
                .with_icon(IconRole::Undo)
                .with_tooltip("Undo the last edit"),
        ),
        ToolbarItem::Tool(
            ToolSpec::new(TOOL_REDO, "Redo")
                .with_icon(IconRole::Redo)
                .with_tooltip("Redo the last undone edit"),
        ),
        ToolbarItem::Separator,
        ToolbarItem::Tool(
            ToolSpec::new(TOOL_FIND, "Find Next")
                .with_icon(IconRole::Search)
                .with_tooltip("Find the next match"),
        ),
        ToolbarItem::Tool(
            ToolSpec::new(TOOL_INDENT, "Indent")
                .with_icon(IconRole::ListBulleted)
                .with_tooltip("Indent the selected lines"),
        ),
    ]
}

/// What a tool, a menu item, or the language switch asks the editor to do.
#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
enum Action {
    Undo,
    Redo,
    Find,
    Indent,
    Language(usize),
    Quit,
}

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
fn load_language<B: Backend>(ui: &mut Ui<B>, editor: WidgetId, index: usize) -> GuiResult<()> {
    let (name, sample) = match index {
        0 => ("rust", styled_text_demo::RUST_SAMPLE),
        1 => ("json", styled_text_demo::JSON_SAMPLE),
        _ => ("plain", styled_text_demo::RUST_SAMPLE),
    };
    let lexer = builtin_lexer(name).expect("built-in lexer");
    ui.update_styled_text(editor, |document| {
        document.load(sample)?;
        document.set_lexer(lexer);
        if name == "rust" {
            styled_text_demo::annotate(document);
        }
        Ok::<_, native_gui::StyledTextError>(())
    })??;
    Ok(())
}

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
fn show_status<B: Backend>(ui: &mut Ui<B>, editor: WidgetId, status: WidgetId) -> GuiResult<()> {
    let (line, column) = ui.styled_text_caret(editor)?;
    let document = ui.styled_text(editor)?;
    let state = if document.is_dirty() {
        "modified"
    } else {
        "saved"
    };
    let text = format!(
        "Line {}, column {}  ·  {} lines  ·  {}  ·  {}",
        line + 1,
        column + 1,
        document.line_count(),
        document.lexer_name(),
        state
    );
    ui.set_text(status, &text)
}

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
fn main() {
    let backend = platform_backend::make_backend("NativeGuiRsStyledText").expect("create backend");
    let mut ui = Ui::new(backend);

    let window = ui
        .create(WidgetKind::Window, Some("StyledText widget example"))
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
            spec.text = Some("Editing".to_owned());
            spec.toolbar_items = toolbar_items();
        })
        .expect("toolbar should be created");

    let find_row = ui
        .create(WidgetKind::Container, None)
        .expect("find row should be created");
    ui.set_container_direction(find_row, ContainerDirection::Horizontal)
        .expect("horizontal find row");
    ui.set_container_gap(find_row, 6).expect("find row gap");
    let language = ui
        .create_combo_box(&["Rust", "JSON", "Plain text"])
        .expect("language switch should be created");
    let _ = ui.set_accessible_name(language, "Language");
    let query = ui
        .create(WidgetKind::TextInput, Some("item"))
        .expect("find box should be created");
    let _ = ui.set_accessible_name(query, "Find");

    let editor = ui
        .create_styled_text(styled_text_demo::RUST_SAMPLE)
        .expect("styled text should be created");
    let _ = ui.set_accessible_name(editor, "Source");
    ui.set_styled_text_lexer(editor, builtin_lexer("rust").expect("rust lexer"))
        .expect("lexer");
    ui.update_styled_text(editor, styled_text_demo::annotate)
        .expect("annotations");
    ui.set_flex_grow(editor, 1.0).expect("editor grows");

    let status = ui
        .create(WidgetKind::Label, Some(""))
        .expect("status label should be created");

    ui.attach(window, column).expect("attach column");
    ui.attach(column, toolbar).expect("attach toolbar");
    ui.attach(column, find_row).expect("attach find row");
    for part in [language, query] {
        ui.attach(find_row, part).expect("attach find row part");
    }
    ui.set_flex_grow(query, 1.0).expect("find box grows");
    ui.attach(column, editor).expect("attach editor");
    ui.attach(column, status).expect("attach status");
    native_gui::menu! { ui => window:
        _file "File" {
            quit "Quit" @ "Ctrl+Q",
        },
        _edit "Edit" {
            undo "Undo" @ "Ctrl+Z",
            redo "Redo" @ "Ctrl+Y",
            find "Find Next" @ "F3",
            indent "Indent Lines" @ "Ctrl+]",
        },
        _view "Language" {
            rust "Rust",
            json "JSON",
            plain "Plain Text",
        },
    }

    ui.set_layout_root(window).expect("layout root");
    ui.set_size(window, 720, 560).expect("window size");
    ui.show(window).expect("show window");
    ui.set_text_selection(editor, 0, 0).expect("caret at start");
    show_status(&mut ui, editor, status).expect("status");

    // A capture or smoke runner can bound this run with
    // NATIVE_GUI_WIDGET_STYLED_TEXT_AUTOCLOSE_MS (or the shared
    // NATIVE_GUI_EXAMPLE_AUTOCLOSE_MS).
    let autoclose = platform_backend::Autoclose::from_env();
    platform_backend::run_until_closed_with(
        &mut ui,
        &autoclose,
        |ui, event| -> GuiResult<LoopFlow> {
            let action = match &event {
                UiEvent::ToolActivated { widget_id, tool_id } if *widget_id == toolbar => {
                    match *tool_id {
                        TOOL_UNDO => Some(Action::Undo),
                        TOOL_REDO => Some(Action::Redo),
                        TOOL_FIND => Some(Action::Find),
                        TOOL_INDENT => Some(Action::Indent),
                        _ => None,
                    }
                }
                UiEvent::MenuItemSelected { item_id, .. } => {
                    let item = *item_id;
                    [
                        (undo, Action::Undo),
                        (redo, Action::Redo),
                        (find, Action::Find),
                        (indent, Action::Indent),
                        (rust, Action::Language(0)),
                        (json, Action::Language(1)),
                        (plain, Action::Language(2)),
                        (quit, Action::Quit),
                    ]
                    .into_iter()
                    .find(|(id, _)| *id == item)
                    .map(|(_, action)| action)
                }
                UiEvent::SelectionChanged {
                    widget_id,
                    index: Some(index),
                    ..
                } if *widget_id == language => Some(Action::Language(*index)),
                _ => None,
            };
            let action_taken = action.is_some();
            match action {
                Some(Action::Undo) => {
                    ui.styled_text_undo(editor)?;
                }
                Some(Action::Redo) => {
                    ui.styled_text_redo(editor)?;
                }
                Some(Action::Find) => {
                    let needle = ui.text(query)?.to_owned();
                    if ui
                        .styled_text_find(editor, &needle, FindOptions::default())?
                        .is_none()
                    {
                        ui.set_text(status, &format!("\u{201c}{needle}\u{201d} not found"))?;
                        return Ok(LoopFlow::Continue);
                    }
                    ui.focus(editor)?;
                }
                Some(Action::Indent) => {
                    let lines = ui.styled_text_selected_lines(editor)?;
                    ui.update_styled_text(editor, |document| document.indent_lines(lines))??;
                }
                Some(Action::Language(index)) => {
                    load_language(ui, editor, index)?;
                    if ui.selected_index(language)? != Some(index) {
                        ui.set_selected_index(language, index)?;
                    }
                }
                Some(Action::Quit) => return Ok(LoopFlow::Exit),
                None => {}
            }
            if action_taken {
                show_status(ui, editor, status)?;
            }
            match event {
                UiEvent::StyledTextModified { widget_id, .. }
                | UiEvent::StyledTextSavePointChanged { widget_id, .. }
                    if widget_id == editor =>
                {
                    show_status(ui, editor, status)?;
                }
                _ => {}
            }
            Ok(LoopFlow::Continue)
        },
    )
    .expect("event loop should run");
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
