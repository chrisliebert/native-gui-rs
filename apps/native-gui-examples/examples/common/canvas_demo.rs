//! Scene shared by `gui_widget_canvas` and `mock_widget_canvas`.

use native_gui::{CanvasPrimitive, CanvasRect, CanvasScene, Color};

/// Logical size of the drawing.
pub const WIDTH: f32 = 600.0;
/// Logical height of the drawing.
pub const HEIGHT: f32 = 320.0;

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

fn arrow(scene: &mut CanvasScene, from: i32, to: i32) {
    let color = Color::rgb(0x55, 0x5f, 0x6d);
    scene.primitives.push(CanvasPrimitive::Line {
        from: (from, 145),
        to: (to, 145),
        color,
        width: 2,
    });
    scene.primitives.push(CanvasPrimitive::Line {
        from: (to - 10, 138),
        to: (to, 145),
        color,
        width: 2,
    });
    scene.primitives.push(CanvasPrimitive::Line {
        from: (to - 10, 152),
        to: (to, 145),
        color,
        width: 2,
    });
}

/// A small pipeline diagram: three boxes joined by arrows, with a caption.
pub fn diagram() -> CanvasScene {
    let mut scene = CanvasScene::new(WIDTH, HEIGHT);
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

/// A round-cornered square marker centred on `(x, y)`.
pub fn marker(x: i32, y: i32) -> CanvasPrimitive {
    CanvasPrimitive::Rect {
        rect: CanvasRect {
            x: x - 6,
            y: y - 6,
            width: 12,
            height: 12,
        },
        fill: Some(Color::rgb(0xd9, 0x3f, 0x3f)),
        stroke: None,
        stroke_width: 0,
    }
}
