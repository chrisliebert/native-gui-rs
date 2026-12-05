//! Scenes for the advanced controls: PropertyGrid and StyledText.
//!
//! Each scene mirrors its desktop example: the same window title, menu bar,
//! art-provider toolbar, model, and document, so the Web and TUI captures
//! show what the desktop example shows.

#[cfg(feature = "styled-text")]
use native_gui_core::{builtin_lexer, FindOptions, StyledDocument};
use native_gui_core::{
    Backend, Color, ContainerDirection, GuiResult, IconRole, TextStyle, ToolId, ToolSpec,
    ToolbarItem, Ui, WidgetId, WidgetKind,
};
#[cfg(feature = "property-grid")]
use native_gui_core::{PropertyEditor, PropertyModel, PropertyValue};

use crate::{attach, frame, menu_bar, title_for};

fn tool(id: u64, label: &str, icon: IconRole, tooltip: &str) -> ToolbarItem {
    ToolbarItem::Tool(
        ToolSpec::new(ToolId(id), label)
            .with_icon(icon)
            .with_tooltip(tooltip),
    )
}

fn toolbar<B: Backend>(
    ui: &mut Ui<B>,
    parent: WidgetId,
    name: &str,
    items: Vec<ToolbarItem>,
) -> GuiResult<WidgetId> {
    let toolbar = ui.create_with(WidgetKind::Toolbar, |spec| {
        spec.text = Some(name.to_owned());
        spec.toolbar_items = items;
    })?;
    attach(ui, parent, toolbar)?;
    Ok(toolbar)
}

/// The inspector model shown by `gui_widget_property_grid`.
#[cfg(feature = "property-grid")]
pub fn inspector_model() -> PropertyModel {
    let mut model = PropertyModel::new();
    let add = |model: &mut PropertyModel, parent, label: &str, editor, value| {
        model
            .add_property(Some(parent), label, editor, value)
            .expect("inspector property")
    };
    let appearance = model.add_category(None, "Appearance").expect("category");
    add(
        &mut model,
        appearance,
        "Caption",
        PropertyEditor::Text,
        PropertyValue::Text("Save changes".into()),
    );
    add(
        &mut model,
        appearance,
        "Visible",
        PropertyEditor::Checkbox,
        PropertyValue::Bool(true),
    );
    add(
        &mut model,
        appearance,
        "Accent color",
        PropertyEditor::Color,
        PropertyValue::Color(Color::rgb(0x41, 0x69, 0xE1)),
    );
    add(
        &mut model,
        appearance,
        "Opacity",
        PropertyEditor::Numeric,
        PropertyValue::Float(0.9),
    );
    let layout = model.add_category(None, "Layout").expect("category");
    add(
        &mut model,
        layout,
        "Width",
        PropertyEditor::Numeric,
        PropertyValue::Int(120),
    );
    add(
        &mut model,
        layout,
        "Alignment",
        PropertyEditor::Choice,
        PropertyValue::Enum {
            selected: 1,
            options: vec!["Start".into(), "Center".into(), "End".into()],
        },
    );
    add(
        &mut model,
        layout,
        "Padding (x, y)",
        PropertyEditor::Composite,
        PropertyValue::Aggregate(vec![PropertyValue::Int(8), PropertyValue::Int(4)]),
    );
    add(
        &mut model,
        layout,
        "Anchors",
        PropertyEditor::Choice,
        PropertyValue::Flags {
            selected: vec![0, 3],
            options: vec!["Left".into(), "Top".into(), "Right".into(), "Bottom".into()],
        },
    );
    let details = model.add_category(None, "Details").expect("category");
    add(
        &mut model,
        details,
        "Created",
        PropertyEditor::Date,
        PropertyValue::Date("2026-12-04".into()),
    );
    let object_id = add(
        &mut model,
        details,
        "Object id",
        PropertyEditor::Text,
        PropertyValue::Text("button-1".into()),
    );
    model.set_read_only(object_id, true).expect("read only");
    model
}

/// `gui_widget_property_grid`: menu bar, inspector toolbar, grid, status.
#[cfg(feature = "property-grid")]
pub(crate) fn scene_property_grid<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, column) = frame(
        ui,
        title_for("gui_widget_property_grid").unwrap(),
        Some((520, 760)),
    )?;
    menu_bar(
        ui,
        window,
        &[
            (
                "File",
                &[("Reset Values", Some("Ctrl+R")), ("Quit", Some("Ctrl+Q"))],
            ),
            (
                "View",
                &[
                    ("Categorized", None),
                    ("Flat List", None),
                    ("Expand All", Some("Ctrl+E")),
                    ("Collapse All", Some("Ctrl+Shift+E")),
                ],
            ),
        ],
    )?;
    ui.set_container_gap(column, 8)?;
    toolbar(
        ui,
        column,
        "Inspector",
        vec![
            tool(1, "Reset", IconRole::Undo, "Restore every value"),
            tool(2, "Expand", IconRole::ListBulleted, "Expand every group"),
            tool(3, "Collapse", IconRole::NavigateUp, "Collapse every group"),
            ToolbarItem::Separator,
            ToolbarItem::Tool(
                ToolSpec::new(ToolId(10), "Categorized")
                    .with_icon(IconRole::Folder)
                    .with_radio_group(ToolId(10))
                    .with_checked(true)
                    .with_tooltip("Group properties by category"),
            ),
            ToolbarItem::Tool(
                ToolSpec::new(ToolId(11), "Flat")
                    .with_icon(IconRole::ListNumbered)
                    .with_radio_group(ToolId(10))
                    .with_tooltip("One flat list"),
            ),
        ],
    )?;
    let grid = ui.create_property_grid(inspector_model())?;
    let _ = ui.set_accessible_name(grid, "Inspector");
    ui.set_flex_grow(grid, 1.0)?;
    attach(ui, column, grid)?;
    let status = ui.create(
        WidgetKind::Label,
        Some("Edit a value to see the change here."),
    )?;
    attach(ui, column, status)?;
    Ok(window)
}

/// The Rust document shown by `gui_widget_styled_text`.
#[cfg(feature = "styled-text")]
pub const STYLED_TEXT_SAMPLE: &str = r#"// A tiny inventory report.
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

/// Adds the example's annotations: a band on the `for` loop line and a red
/// underline on `unused`.
#[cfg(feature = "styled-text")]
fn annotate(document: &mut StyledDocument) {
    if let Some(found) = document.find("for item", 0, FindOptions::default()) {
        let line = document.line_of(found.start);
        let _ = document.add_marker(line, Color::rgb(0xff, 0xf1, 0xb8));
    }
    let whole_word = FindOptions {
        whole_word: true,
        ..FindOptions::default()
    };
    if let Some(found) = document.find("unused", 0, whole_word) {
        let _ = document.add_indicator(
            found,
            TextStyle::new()
                .underline(true)
                .fg_color(Color::rgb(0xc8, 0x1e, 0x1e)),
        );
    }
}

/// `gui_widget_styled_text`: menu bar, editing toolbar, find row, editor, status.
#[cfg(feature = "styled-text")]
pub(crate) fn scene_styled_text<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, column) = frame(
        ui,
        title_for("gui_widget_styled_text").unwrap(),
        Some((720, 560)),
    )?;
    menu_bar(
        ui,
        window,
        &[
            ("File", &[("Quit", Some("Ctrl+Q"))]),
            (
                "Edit",
                &[
                    ("Undo", Some("Ctrl+Z")),
                    ("Redo", Some("Ctrl+Y")),
                    ("Find Next", Some("F3")),
                    ("Indent Lines", Some("Ctrl+]")),
                ],
            ),
            (
                "Language",
                &[("Rust", None), ("JSON", None), ("Plain Text", None)],
            ),
        ],
    )?;
    ui.set_container_gap(column, 8)?;
    toolbar(
        ui,
        column,
        "Editing",
        vec![
            tool(1, "Undo", IconRole::Undo, "Undo the last edit"),
            tool(2, "Redo", IconRole::Redo, "Redo the last undone edit"),
            ToolbarItem::Separator,
            tool(3, "Find Next", IconRole::Search, "Find the next match"),
            tool(
                4,
                "Indent",
                IconRole::ListBulleted,
                "Indent the selected lines",
            ),
        ],
    )?;
    let find_row = ui.create(WidgetKind::Container, None)?;
    ui.set_container_direction(find_row, ContainerDirection::Horizontal)?;
    ui.set_container_gap(find_row, 6)?;
    attach(ui, column, find_row)?;
    let language = ui.create_combo_box(&["Rust", "JSON", "Plain text"])?;
    let _ = ui.set_accessible_name(language, "Language");
    attach(ui, find_row, language)?;
    let query = ui.create(WidgetKind::TextInput, Some("item"))?;
    let _ = ui.set_accessible_name(query, "Find");
    ui.set_flex_grow(query, 1.0)?;
    attach(ui, find_row, query)?;
    let editor = ui.create_styled_text(STYLED_TEXT_SAMPLE)?;
    let _ = ui.set_accessible_name(editor, "Source");
    if let Some(lexer) = builtin_lexer("rust") {
        ui.set_styled_text_lexer(editor, lexer)?;
    }
    ui.update_styled_text(editor, annotate)?;
    ui.set_flex_grow(editor, 1.0)?;
    attach(ui, column, editor)?;
    let summary = {
        let document = ui.styled_text(editor)?;
        format!(
            "Line 1, column 1  \u{b7}  {} lines  \u{b7}  {}  \u{b7}  saved",
            document.line_count(),
            document.lexer_name()
        )
    };
    let status = ui.create(WidgetKind::Label, Some(&summary))?;
    attach(ui, column, status)?;
    Ok(window)
}
