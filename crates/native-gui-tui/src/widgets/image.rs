//! `Image` renderer (enabled by the `widgets-media` family).
//!
//! The headless lane has no raster compositor, so an image is represented by
//! its source, fit mode, and a deterministic cell pattern inside the allocated
//! bounds. This is the lane's real mapping, not a capability placeholder.

use native_gui_core::{LabelAlignment, WidgetSpec};

use crate::render::{fit, Painter, Rect, MUTED_FG};

/// Draws an `Image` as a bordered source panel and cell pattern.
pub(crate) fn draw_image(painter: &mut Painter<'_, '_>, spec: &WidgetSpec, rect: Rect) {
    if rect.is_empty() {
        return;
    }
    let style = painter.style_for(spec);
    painter.draw_box(rect, style.with_fg(MUTED_FG), Some("Image"));
    let inner = rect.inset(1);
    if inner.is_empty() {
        return;
    }
    let source = spec.image_source.as_deref().unwrap_or("(no image source)");
    painter.put_line(
        inner,
        0,
        &fit(&format!("source: {source}"), inner.width),
        style,
        LabelAlignment::Left,
    );
    if inner.height > 1 {
        painter.put_line(
            inner,
            1,
            &fit(&format!("fit: {:?}", spec.image_fit), inner.width),
            painter.muted_style(spec),
            LabelAlignment::Left,
        );
    }
    // Deterministic diagonal pattern stands in for the raster pixels.
    let pattern_style = painter.muted_style(spec);
    for row in 2..inner.height {
        for col in 0..inner.width {
            if (row + col) % 3 == 0 {
                painter
                    .grid
                    .put(inner.row + row, inner.col + col, '/', pattern_style);
            }
        }
    }
}
