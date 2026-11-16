//! The contract-defined capability placeholder renderer.
//!
//! Only capability classes the TUI substrate genuinely cannot provide may use
//! this surface: GPU canvases, OS pickers, and tray/notification-area icons.
//! The visible text must name both the capability and the literal lane name
//! (`TUI`); see `docs/design/tui-and-wasm-screenshot-contract.md`.

use native_gui_core::WidgetSpec;

use crate::grid::CellStyle;
use crate::render::{Painter, Rect, MUTED_FG};

/// Draws a bordered, non-interactive capability placeholder.
///
/// The first line always reads `<capability> - unsupported on TUI lane`, so a
/// capture can never be mistaken for native-capability evidence.
#[cfg_attr(not(feature = "widgets-pickers"), allow(dead_code))]
pub(crate) fn draw_capability_placeholder(
    painter: &mut Painter<'_, '_>,
    spec: &WidgetSpec,
    rect: Rect,
    capability: &str,
    detail: &str,
) {
    if rect.is_empty() {
        return;
    }
    let base = painter.style_for(spec);
    painter.fill(rect, base);
    let border = CellStyle::new(MUTED_FG, base.bg);
    painter.draw_box(rect, border, None);

    let inner = rect.inset(1);
    if inner.is_empty() {
        painter.put_clipped(
            rect,
            rect.row,
            rect.col,
            &format!("{capability} - unsupported on TUI lane"),
            base,
        );
        return;
    }

    let title = format!("{capability} - unsupported on TUI lane");
    if inner.width >= title.chars().count() {
        painter.put_line(
            inner,
            0,
            &title,
            base.with_bold(true),
            native_gui_core::LabelAlignment::Left,
        );
        if inner.height > 1 {
            painter.put_line(
                inner,
                1,
                "[degraded capability placeholder]",
                base.with_fg(MUTED_FG),
                native_gui_core::LabelAlignment::Left,
            );
        }
        if inner.height > 2 && !detail.is_empty() {
            painter.put_line(
                inner,
                2,
                &format!("detail: {detail}"),
                base,
                native_gui_core::LabelAlignment::Left,
            );
        }
        return;
    }

    // Narrow allocations must still show both the capability and the lane.
    // Split the refusal across lines instead of clipping the lane name away.
    painter.put_line(
        inner,
        0,
        capability,
        base.with_bold(true),
        native_gui_core::LabelAlignment::Left,
    );
    if inner.height > 1 {
        painter.put_line(
            inner,
            1,
            "unsupported on TUI lane",
            base,
            native_gui_core::LabelAlignment::Left,
        );
    }
    if inner.height > 2 {
        painter.put_line(
            inner,
            2,
            "[degraded capability placeholder]",
            base.with_fg(MUTED_FG),
            native_gui_core::LabelAlignment::Left,
        );
    }
    if inner.height > 3 && !detail.is_empty() {
        painter.put_line(
            inner,
            3,
            &format!("detail: {detail}"),
            base,
            native_gui_core::LabelAlignment::Left,
        );
    }
}
