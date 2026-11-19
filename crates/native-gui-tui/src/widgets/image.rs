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
    // An inline data URI is kilobytes of base64/percent-encoding; printing
    // its first cells said nothing useful (B-1560). Name the media type.
    let source = match source.strip_prefix("data:") {
        Some(rest) => {
            let mime = rest.split([';', ',']).next().unwrap_or("");
            let mime = if mime.is_empty() { "image" } else { mime };
            format!("embedded {mime}")
        }
        None => source.to_owned(),
    };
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
    // A sparse, staggered dot grid stands in for the raster pixels. The
    // old dense '/' hatching read as stray text in captures (B-1560).
    let pattern_style = painter.muted_style(spec);
    for row in 2..inner.height {
        for col in 0..inner.width {
            if col % 4 == (row % 2) * 2 {
                painter.grid.put(
                    inner.row + row,
                    inner.col + col,
                    '\u{00B7}',
                    pattern_style,
                );
            }
        }
    }
}
