//! Scenes for `gui_widget_rich_text` and `gui_widget_canvas`.
//!
//! Each scene mirrors its desktop example: the same window title, menu bar,
//! art-provider toolbar, document or drawing, and status line, so the Web and
//! TUI captures show what the desktop example shows.

use native_gui_core::{
    Backend, Color, GuiResult, IconRole, ToolId, ToolSpec, ToolbarItem, Ui, WidgetId, WidgetKind,
};
#[cfg(feature = "widgets-canvas")]
use native_gui_core::{CanvasPrimitive, CanvasRect, CanvasScene};
#[cfg(feature = "widgets-text")]
use native_gui_core::{TextRun, TextStyle};

use crate::{attach, child, frame, menu_bar, title_for};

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

/// The document shown by `gui_widget_rich_text`; plain ASCII, so byte and
/// character offsets agree.
pub const RICH_TEXT_DOCUMENT: &str = "Release notes\n\
\n\
This build adds bold, italic and underlined text, inline links such as the \
project site, and highlighted phrases.\n\
\n\
Select some text, then use the toolbar or the Format menu to style it. \
Reset Formatting puts the original styling back.\n";

#[cfg(feature = "widgets-text")]
fn range_of(needle: &str) -> std::ops::Range<usize> {
    let start = RICH_TEXT_DOCUMENT.find(needle).unwrap_or(0);
    start..start + needle.len()
}

/// The document's initial styling, matching the desktop example.
#[cfg(feature = "widgets-text")]
pub fn rich_text_runs() -> Vec<TextRun> {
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

/// `gui_widget_rich_text`: menu bar, format toolbar, document, status.
pub(crate) fn scene_rich_text<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, column) = frame(
        ui,
        title_for("gui_widget_rich_text").unwrap(),
        Some((640, 420)),
    )?;
    menu_bar(
        ui,
        window,
        &[
            ("File", &[("Quit", Some("Ctrl+Q"))]),
            (
                "Format",
                &[
                    ("Bold", Some("Ctrl+B")),
                    ("Italic", Some("Ctrl+I")),
                    ("Strikethrough", None),
                    ("Reset Formatting", None),
                ],
            ),
        ],
    )?;
    ui.set_container_gap(column, 8)?;
    toolbar(
        ui,
        column,
        "Format",
        vec![
            tool(1, "Bold", IconRole::FormatBold, "Make the selection bold"),
            tool(
                2,
                "Italic",
                IconRole::FormatItalic,
                "Make the selection italic",
            ),
            tool(
                3,
                "Strikethrough",
                IconRole::FormatStrikethrough,
                "Strike through the selection",
            ),
            ToolbarItem::Separator,
            tool(10, "Reset", IconRole::Undo, "Put the original styling back"),
        ],
    )?;
    #[cfg(feature = "widgets-text")]
    {
        let editor = ui.create(WidgetKind::RichText, Some(RICH_TEXT_DOCUMENT))?;
        let _ = ui.set_accessible_name(editor, "Release notes");
        ui.set_flex_grow(editor, 1.0)?;
        attach(ui, column, editor)?;
        ui.set_rich_text_runs(editor, &rich_text_runs())?;
    }
    #[cfg(not(feature = "widgets-text"))]
    child(
        ui,
        column,
        WidgetKind::Label,
        Some("[RichText widget requires the widgets-text feature]"),
    )?;
    child(
        ui,
        column,
        WidgetKind::Label,
        Some("Select text to style it."),
    )?;
    Ok(window)
}

#[cfg(feature = "widgets-canvas")]
fn node(scene: &mut CanvasScene, x: i32, label: &str, fill: Color) {
    scene.primitives.push(CanvasPrimitive::Rect {
        rect: CanvasRect {
            x,
            y: 110,
            width: 140,
            height: 70,
        },
        fill: Some(fill),
        stroke: Some(Color::rgb(0x2f, 0x4f, 0x80)),
        stroke_width: 2,
    });
    scene.primitives.push(CanvasPrimitive::Text {
        pos: (x + 18, 152),
        text: label.to_owned(),
        color: Color::rgb(0x1f, 0x2a, 0x3a),
        size: 16,
    });
}

#[cfg(feature = "widgets-canvas")]
fn arrow(scene: &mut CanvasScene, from: i32, to: i32) {
    let color = Color::rgb(0x55, 0x5f, 0x6d);
    for (start, end) in [
        ((from, 145), (to, 145)),
        ((to - 10, 138), (to, 145)),
        ((to - 10, 152), (to, 145)),
    ] {
        scene.primitives.push(CanvasPrimitive::Line {
            from: start,
            to: end,
            color,
            width: 2,
        });
    }
}

/// The pipeline diagram drawn by `gui_widget_canvas`.
#[cfg(feature = "widgets-canvas")]
pub fn canvas_diagram() -> CanvasScene {
    let mut scene = CanvasScene::new(600.0, 320.0);
    scene.primitives.push(CanvasPrimitive::Text {
        pos: (20, 40),
        text: "Click anywhere to drop a marker".to_owned(),
        color: Color::rgb(0x44, 0x4c, 0x56),
        size: 14,
    });
    node(&mut scene, 20, "Input", Color::rgb(0xdc, 0xeb, 0xff));
    node(&mut scene, 230, "Layout", Color::rgb(0xe6, 0xf4, 0xe1));
    node(&mut scene, 440, "Paint", Color::rgb(0xfd, 0xe9, 0xd5));
    arrow(&mut scene, 160, 230);
    arrow(&mut scene, 370, 440);
    scene.primitives.push(CanvasPrimitive::Line {
        from: (20, 240),
        to: (580, 240),
        color: Color::rgb(0xc4, 0xc9, 0xd0),
        width: 1,
    });
    scene
}

/// `gui_widget_canvas`: menu bar, drawing toolbar, diagram, status.
pub(crate) fn scene_canvas<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let (window, column) = frame(
        ui,
        title_for("gui_widget_canvas").unwrap(),
        Some((640, 470)),
    )?;
    menu_bar(
        ui,
        window,
        &[
            (
                "File",
                &[("Clear Markers", Some("Ctrl+N")), ("Quit", Some("Ctrl+Q"))],
            ),
            (
                "Edit",
                &[("Undo Marker", Some("Ctrl+Z")), ("Redraw Diagram", None)],
            ),
        ],
    )?;
    ui.set_container_gap(column, 8)?;
    toolbar(
        ui,
        column,
        "Drawing",
        vec![
            tool(1, "Clear", IconRole::New, "Remove every marker"),
            tool(2, "Undo", IconRole::Undo, "Remove the last marker"),
            ToolbarItem::Separator,
            tool(10, "Redraw", IconRole::Refresh, "Draw the diagram again"),
        ],
    )?;
    #[cfg(feature = "widgets-canvas")]
    {
        let canvas = ui.create(WidgetKind::Canvas, None)?;
        let _ = ui.set_accessible_name(canvas, "Pipeline diagram");
        ui.set_min_size(canvas, 600, 320)?;
        ui.set_flex_grow(canvas, 1.0)?;
        attach(ui, column, canvas)?;
        ui.set_canvas_scene(canvas, &canvas_diagram())?;
    }
    #[cfg(not(feature = "widgets-canvas"))]
    child(
        ui,
        column,
        WidgetKind::Label,
        Some("[Canvas widget requires the widgets-canvas feature]"),
    )?;
    child(ui, column, WidgetKind::Label, Some("No markers yet."))?;
    Ok(window)
}
