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
    painter.fill(rect, style);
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

    if scene.primitives.is_empty() {
        painter.put_line(
            inner,
            0,
            "(empty scene)",
            painter.muted_style(spec),
            LabelAlignment::Left,
        );
        return;
    }

    let scale_x = inner.width as f32 / scene.logical_width.max(1.0);
    let scale_y = inner.height as f32 / scene.logical_height.max(1.0);
    // A typical ER table is ~150x140 px. Below ~8 cells wide the boxes land
    // on top of each other and the right-hand SQL pane looks like noise, so
    // switch to a compact labeled-card layout instead of a scaled sketch.
    let cramped = (150.0 * scale_x) < 8.0 || (140.0 * scale_y) < 4.0;

    if cramped {
        draw_cramped_canvas(painter, scene, inner, style);
        return;
    }

    let map_x = |x: i32| {
        inner.col + ((x.max(0) as f32 * scale_x) as usize).min(inner.width.saturating_sub(1))
    };
    let map_y = |y: i32| {
        inner.row + ((y.max(0) as f32 * scale_y) as usize).min(inner.height.saturating_sub(1))
    };
    let clip = |row: usize, col: usize| {
        row < inner.bottom() && col < inner.right() && row >= inner.row && col >= inner.col
    };

    // Drop the full-scene backdrop (designed as a light page) and paint cards
    // with terminal-adapted fills so white blocks do not punch through.
    for primitive in &scene.primitives {
        if let CanvasPrimitive::Rect {
            rect: shape,
            fill,
            stroke,
            ..
        } = primitive
        {
            if is_scene_backdrop(shape, scene.logical_width, scene.logical_height) {
                continue;
            }
            if is_shadow_rect(shape, &scene.primitives) {
                continue;
            }
            let fill_color = fill.map(crate::render::adapt_terminal_background);
            let stroke_color = (*stroke)
                .or(fill_color)
                .unwrap_or(Color::rgb(0x8a, 0x92, 0x9c));
            let x0 = map_x(shape.x);
            let y0 = map_y(shape.y);
            let x1 = map_x(shape.x.saturating_add(shape.width.max(1)));
            let y1 = map_y(shape.y.saturating_add(shape.height.max(1)));
            if let Some(fill_color) = fill_color {
                if x1 > x0 && y1 > y0 {
                    let w = (x1 - x0).max(1);
                    let h = (y1 - y0).max(1);
                    painter.fill(
                        Rect::new(y0, x0, w, h),
                        CellStyle::new(crate::render::readable_foreground(fill_color), fill_color),
                    );
                }
            }
            let cell_style = CellStyle::new(stroke_color, fill_color.unwrap_or(style.bg));
            if x1 >= x0 && y1 >= y0 {
                for col in x0..=x1 {
                    if clip(y0, col) {
                        painter.grid.put(y0, col, '-', cell_style);
                    }
                    if clip(y1, col) {
                        painter.grid.put(y1, col, '-', cell_style);
                    }
                }
                for row in y0..=y1 {
                    if clip(row, x0) {
                        painter.grid.put(row, x0, '|', cell_style);
                    }
                    if clip(row, x1) {
                        painter.grid.put(row, x1, '|', cell_style);
                    }
                }
            }
        }
    }

    for primitive in &scene.primitives {
        match primitive {
            CanvasPrimitive::Line {
                from,
                to,
                color,
                width: _,
            } => {
                if cramped {
                    continue;
                }
                let cell_style =
                    CellStyle::new(crate::render::adapt_terminal_background(*color), style.bg);
                let (x0, y0) = (map_x(from.0) as f32, map_y(from.1) as f32);
                let (x1, y1) = (map_x(to.0) as f32, map_y(to.1) as f32);
                for step in 0..=32 {
                    let t = step as f32 / 32.0;
                    let x = (x0 + (x1 - x0) * t).round() as usize;
                    let y = (y0 + (y1 - y0) * t).round() as usize;
                    if clip(y, x) {
                        painter.grid.put(y, x, '+', cell_style);
                    }
                }
            }
            CanvasPrimitive::Text {
                pos,
                text,
                color,
                size: _,
            } => {
                let bg = style.bg;
                let fg = {
                    let adapted = crate::render::adapt_terminal_background(*color);
                    // Dark text authored for a light canvas would vanish on
                    // the terminal background; pick a readable colour instead.
                    if contrast_ok(adapted, bg) {
                        adapted
                    } else {
                        crate::render::readable_foreground(bg)
                    }
                };
                let cell_style = CellStyle::new(fg, bg);
                let col = map_x(pos.0);
                let row = map_y(pos.1);
                if clip(row, col) {
                    painter.put_str(
                        row,
                        col,
                        text,
                        cell_style,
                        inner.right().saturating_sub(col),
                    );
                }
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
            CanvasPrimitive::Rect { .. } => {}
        }
    }
}

fn is_scene_backdrop(
    shape: &native_gui_core::CanvasRect,
    logical_width: f32,
    logical_height: f32,
) -> bool {
    let w = shape.width as f32;
    let h = shape.height as f32;
    shape.x <= 2 && shape.y <= 2 && w >= logical_width * 0.85 && h >= logical_height * 0.85
}

fn is_shadow_rect(shape: &native_gui_core::CanvasRect, primitives: &[CanvasPrimitive]) -> bool {
    primitives.iter().any(|primitive| {
        if let CanvasPrimitive::Rect { rect: other, .. } = primitive {
            if std::ptr::eq(other, shape) {
                return false;
            }
            let dx = (other.x - shape.x).abs();
            let dy = (other.y - shape.y).abs();
            other.width == shape.width
                && other.height == shape.height
                && dx > 0
                && dx <= 4
                && dy > 0
                && dy <= 4
                && (other.x < shape.x || other.y < shape.y)
        } else {
            false
        }
    })
}

fn contrast_ok(fg: Color, bg: Color) -> bool {
    let lum = |c: Color| 0.299 * c.r as f32 + 0.587 * c.g as f32 + 0.114 * c.b as f32;
    (lum(fg) - lum(bg)).abs() >= 80.0
}

type CanvasCardLine = (i32, i32, String, Color);
type CanvasCard = (native_gui_core::CanvasRect, Vec<CanvasCardLine>);

/// Packs filled boxes and their captions into a readable card grid when the
/// cell surface is too small for a scaled sketch.
fn draw_cramped_canvas(
    painter: &mut Painter<'_, '_>,
    scene: &native_gui_core::CanvasScene,
    inner: Rect,
    style: CellStyle,
) {
    let mut cards: Vec<CanvasCard> = Vec::new();
    for primitive in &scene.primitives {
        if let CanvasPrimitive::Rect {
            rect: shape, fill, ..
        } = primitive
        {
            if fill.is_none() {
                continue;
            }
            if is_scene_backdrop(shape, scene.logical_width, scene.logical_height) {
                continue;
            }
            if is_shadow_rect(shape, &scene.primitives) {
                continue;
            }
            // Prefer the large body rects (a header bar is short).
            if shape.height < 40 || shape.width < 80 {
                continue;
            }
            cards.push((*shape, Vec::new()));
        }
    }
    // Dedup almost-identical body rects (body + outline pair).
    cards.sort_by_key(|(shape, _)| {
        (
            shape.y,
            shape.x,
            std::cmp::Reverse(shape.width * shape.height),
        )
    });
    let mut unique = Vec::new();
    for (shape, texts) in cards {
        if unique
            .iter()
            .any(|(other, _): &(native_gui_core::CanvasRect, _)| {
                (other.x - shape.x).abs() <= 4 && (other.y - shape.y).abs() <= 4
            })
        {
            continue;
        }
        unique.push((shape, texts));
    }

    for primitive in &scene.primitives {
        if let CanvasPrimitive::Text {
            pos, text, color, ..
        } = primitive
        {
            if let Some((_, texts)) = unique.iter_mut().find(|(shape, _)| {
                pos.0 >= shape.x
                    && pos.1 >= shape.y
                    && pos.0 <= shape.x + shape.width
                    && pos.1 <= shape.y + shape.height
            }) {
                texts.push((pos.0, pos.1, text.clone(), *color));
            }
        }
    }

    if unique.is_empty() {
        // Fall back to just printing the scene's text runs.
        let mut row = inner.row;
        for primitive in &scene.primitives {
            if let CanvasPrimitive::Text { text, .. } = primitive {
                if row >= inner.bottom() {
                    break;
                }
                painter.put_str(row, inner.col, text, style, inner.width);
                row += 1;
            }
        }
        return;
    }

    let n = unique.len();
    let cols = if inner.width >= 42 {
        3
    } else if inner.width >= 28 {
        2
    } else {
        1
    };
    let gap = 1;
    let rows_needed = n.div_ceil(cols).max(1);
    let fitted_height = inner
        .height
        .saturating_sub(gap * rows_needed.saturating_sub(1))
        / rows_needed;
    // Prefer a 3-cell card (title only) over dropping tables off the
    // 80x24 grid; 4-cell cards keep a column line when they still fit.
    let card_height = fitted_height.clamp(3, 4);
    let all_fit = fitted_height >= 3;
    let card_width = unique
        .iter()
        .map(|(_, texts)| {
            texts
                .iter()
                .map(|(_, _, text, _)| text.chars().count() + 4)
                .max()
                .unwrap_or(12)
        })
        .max()
        .unwrap_or(16)
        .min((inner.width.saturating_sub(gap * cols.saturating_sub(1))) / cols)
        .max(12)
        .min(inner.width.max(12));
    let mut col = inner.col;
    let mut row = inner.row;
    let mut row_height = 0;
    let mut drawn = 0usize;
    for (shape, mut texts) in unique {
        texts.sort_by_key(|(x, y, _, _)| (*y, *x));
        // ER labels are authored as several Text primitives on one row
        // ("PK", "id", "INTEGER"). Join those so a card is one line per
        // column, not one line per word, and more tables fit on 80x24.
        let mut lines: Vec<(i32, String, Color)> = Vec::new();
        for (x, y, text, color) in texts {
            if let Some((ly, line, _)) = lines.last_mut() {
                if *ly == y {
                    line.push(' ');
                    line.push_str(&text);
                    let _ = x;
                    continue;
                }
            }
            lines.push((y, text, color));
        }
        let max_lines = card_height.saturating_sub(2).max(1);
        if lines.len() > max_lines {
            lines.truncate(max_lines);
        }
        if col + card_width > inner.right() && col > inner.col {
            col = inner.col;
            row = row.saturating_add(row_height + gap);
            row_height = 0;
        }
        let available = inner.bottom().saturating_sub(row);
        if row >= inner.bottom() || available < 3 {
            break;
        }
        let card = Rect::new(
            row,
            col,
            card_width.min(inner.right().saturating_sub(col)),
            card_height.min(available),
        );
        if card.is_empty() || card.height < 3 {
            break;
        }
        let bg = Color::rgb(0x1c, 0x24, 0x32);
        let fg = Color::rgb(0xe6, 0xee, 0xf5);
        let card_style = CellStyle::new(fg, bg);
        painter.fill(card, card_style);
        painter.draw_box(card, card_style.with_fg(Color::rgb(0x6e, 0x8a, 0xa8)), None);
        // If the pane clips a card's right edge, mark the cut instead of
        // silently truncating the border mid-glyph.
        if card.col + card_width > inner.right()
            && card.right() == inner.right()
            && card.height >= 1
        {
            painter.put_str(
                card.row + card.height / 2,
                inner.right().saturating_sub(1),
                "…",
                card_style.with_fg(Color::rgb(0xc0, 0xcb, 0xd8)),
                1,
            );
        }
        for (text_row, (_, text, color)) in (card.row + 1..).zip(lines) {
            if text_row >= card.bottom().saturating_sub(1) {
                break;
            }
            let adapted = crate::render::adapt_terminal_background(color);
            let fg = if contrast_ok(adapted, bg) {
                adapted
            } else {
                fg
            };
            let budget = card.width.saturating_sub(2);
            let display = ellipsize(&text, budget);
            painter.put_str(
                text_row,
                card.col + 1,
                &display,
                CellStyle::new(fg, bg),
                budget,
            );
        }
        let _ = shape;
        drawn += 1;
        row_height = row_height.max(card.height);
        col = col.saturating_add(card.width + gap);
    }
    if !all_fit || drawn < n {
        let remaining = n.saturating_sub(drawn);
        if remaining > 0 && inner.height >= 1 {
            let footer_row = inner.bottom().saturating_sub(1);
            let msg = format!("▾ +{remaining} more");
            painter.put_str(
                footer_row,
                inner.col,
                &msg,
                style.with_fg(Color::rgb(0xc0, 0xcb, 0xd8)),
                inner.width,
            );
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

/// Draws the `GpuCanvas` capability placeholder.
pub(crate) fn draw_gpu_canvas(painter: &mut Painter<'_, '_>, spec: &WidgetSpec, rect: Rect) {
    draw_gpu_placeholder(painter, spec, rect, "GpuCanvas", "no GPU surface");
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

fn ellipsize(text: &str, budget: usize) -> String {
    let count = text.chars().count();
    if budget == 0 {
        String::new()
    } else if count <= budget {
        text.to_owned()
    } else if budget == 1 {
        "…".to_owned()
    } else {
        let keep = budget.saturating_sub(1);
        let mut out: String = text.chars().take(keep).collect();
        out.push('…');
        out
    }
}
