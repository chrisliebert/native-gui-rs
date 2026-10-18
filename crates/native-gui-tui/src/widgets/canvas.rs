//! Canvas-family renderers: the 2D `Canvas` scene and the GPU placeholder
//! surfaces (`VulkanCanvas`, `MetalCanvas`).

use native_gui_core::{CanvasPrimitive, Color, LabelAlignment, WidgetSpec};

use crate::grid::CellStyle;
use crate::render::{Painter, Rect};
use crate::widgets::placeholder::draw_capability_placeholder;

/// Draws a `Canvas` scene as a cell-grid sketch.
pub(crate) fn draw_canvas(painter: &mut Painter<'_, '_>, spec: &WidgetSpec, rect: Rect) {
    if rect.is_empty() {
        return;
    }
    let style = painter.style_for(spec);
    painter.draw_box(rect, style.with_fg(crate::render::MUTED_FG), Some("Canvas"));
    let inner = rect.inset(1);
    if inner.is_empty() {
        return;
    }
    let Some(scene) = spec.canvas_scene.as_ref() else {
        painter.put_line(
            inner,
            0,
            "(no scene)",
            painter.muted_style(spec),
            LabelAlignment::Left,
        );
        return;
    };

    let scale_x = inner.width as f32 / scene.logical_width.max(1.0);
    let scale_y = inner.height as f32 / scene.logical_height.max(1.0);
    let map_x = |x: i32| inner.col + ((x.max(0) as f32 * scale_x) as usize).min(inner.width - 1);
    let map_y = |y: i32| inner.row + ((y.max(0) as f32 * scale_y) as usize).min(inner.height - 1);

    if scene.primitives.is_empty() {
        painter.put_line(
            inner,
            0,
            "(empty scene)",
            painter.muted_style(spec),
            LabelAlignment::Left,
        );
    }

    for primitive in &scene.primitives {
        match primitive {
            CanvasPrimitive::Rect {
                rect: shape,
                fill,
                stroke,
                ..
            } => {
                let color = (*stroke).or(*fill).unwrap_or(Color::rgb(0xd8, 0xd8, 0xd8));
                let cell_style = CellStyle::new(color, style.bg);
                let x0 = map_x(shape.x);
                let y0 = map_y(shape.y);
                let x1 = map_x(shape.x.saturating_add(shape.width.max(1)));
                let y1 = map_y(shape.y.saturating_add(shape.height.max(1)));
                if fill.is_some() && x1 > x0 + 1 && y1 > y0 + 1 {
                    // A filled primitive paints its area with the fill color.
                    painter.fill(
                        Rect::new(y0 + 1, x0 + 1, x1 - x0 - 1, y1 - y0 - 1),
                        CellStyle::new(color, color),
                    );
                }
                for col in x0..=x1.min(inner.right().saturating_sub(1)) {
                    painter.grid.put(y0, col, '-', cell_style);
                    painter.grid.put(
                        y1.min(inner.bottom().saturating_sub(1)),
                        col,
                        '-',
                        cell_style,
                    );
                }
                for row in y0..=y1.min(inner.bottom().saturating_sub(1)) {
                    painter.grid.put(row, x0, '|', cell_style);
                    painter.grid.put(
                        row,
                        x1.min(inner.right().saturating_sub(1)),
                        '|',
                        cell_style,
                    );
                }
            }
            CanvasPrimitive::Line {
                from,
                to,
                color,
                width: _,
            } => {
                let cell_style = CellStyle::new(*color, style.bg);
                let (x0, y0) = (map_x(from.0) as f32, map_y(from.1) as f32);
                let (x1, y1) = (map_x(to.0) as f32, map_y(to.1) as f32);
                for step in 0..=32 {
                    let t = step as f32 / 32.0;
                    let x = (x0 + (x1 - x0) * t).round() as usize;
                    let y = (y0 + (y1 - y0) * t).round() as usize;
                    if x < inner.right() && y < inner.bottom() {
                        painter.grid.put(y, x, '*', cell_style);
                    }
                }
            }
            CanvasPrimitive::Text {
                pos,
                text,
                color,
                size: _,
            } => {
                let cell_style = CellStyle::new(*color, style.bg);
                painter.put_str(
                    map_y(pos.1),
                    map_x(pos.0),
                    text,
                    cell_style,
                    inner.right().saturating_sub(map_x(pos.0)),
                );
            }
            CanvasPrimitive::Image {
                rect: shape,
                source,
            } => {
                painter.put_str(
                    map_y(shape.y),
                    map_x(shape.x),
                    &format!("[img:{source}]"),
                    style,
                    inner.width,
                );
            }
        }
    }
}

/// Draws the `VulkanCanvas` capability placeholder.
pub(crate) fn draw_vulkan_canvas(painter: &mut Painter<'_, '_>, spec: &WidgetSpec, rect: Rect) {
    draw_gpu_placeholder(painter, spec, rect, "VulkanCanvas", "no Vulkan surface");
}

/// Draws the `MetalCanvas` capability placeholder.
pub(crate) fn draw_metal_canvas(painter: &mut Painter<'_, '_>, spec: &WidgetSpec, rect: Rect) {
    draw_gpu_placeholder(painter, spec, rect, "MetalCanvas", "no Metal surface");
}

fn draw_gpu_placeholder(
    painter: &mut Painter<'_, '_>,
    spec: &WidgetSpec,
    rect: Rect,
    capability: &str,
    surface: &str,
) {
    let mut detail = format!("{surface}; headless cell-grid only");
    if painter.ctx.demo_cubes.contains(&spec.id) {
        detail.push_str("; demo cube requested");
    }
    if painter.ctx.gpu_fallbacks.contains(&spec.id) {
        detail.push_str("; degradation fallback");
    }
    draw_capability_placeholder(painter, spec, rect, capability, &detail);
}
