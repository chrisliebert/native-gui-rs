//! Picker-family renderers.
//!
//! `DatePicker` is a real cell-grid control. The OS dialogs (`FileChooserDialog`,
//! `ColorDialog`, `FontDialog`) are capability placeholders: a headless lane
//! has no native picker, so the frame names the capability and `TUI` instead of
//! pretending a native surface exists.

use native_gui_core::{LabelAlignment, WidgetSpec};

use crate::render::{fit, Painter, Rect};
use crate::widgets::placeholder::draw_capability_placeholder;

/// Draws a `DatePicker` as `text [ YYYY-MM-DD v ]`.
pub(crate) fn draw_date_picker(painter: &mut Painter<'_, '_>, spec: &WidgetSpec, rect: Rect) {
    if rect.is_empty() {
        return;
    }
    let style = painter.style_for(spec);
    let prefix = spec
        .text
        .as_deref()
        .map(|text| format!("{text}: "))
        .unwrap_or_default();
    let value = spec.date_value.as_deref().unwrap_or("(no date)");
    painter.put_line(
        rect,
        rect.height.saturating_sub(1) / 2,
        &fit(&format!("{prefix}[ {value} v ]"), rect.width),
        style,
        LabelAlignment::Left,
    );
}

/// Draws the `FileChooserDialog` capability placeholder.
pub(crate) fn draw_file_chooser(painter: &mut Painter<'_, '_>, spec: &WidgetSpec, rect: Rect) {
    let detail = format!("mode: {:?}", spec.file_chooser_mode);
    draw_capability_placeholder(painter, spec, rect, "FileChooserDialog", &detail);
}

/// Draws the `ColorDialog` capability placeholder.
pub(crate) fn draw_color_dialog(painter: &mut Painter<'_, '_>, spec: &WidgetSpec, rect: Rect) {
    let detail = spec
        .color_dialog_data
        .as_ref()
        .map(|data| {
            format!(
                "initial RGBA({}, {}, {}, {})",
                data.initial.r, data.initial.g, data.initial.b, data.initial.a
            )
        })
        .unwrap_or_else(|| "no initial color".to_owned());
    draw_capability_placeholder(painter, spec, rect, "ColorDialog", &detail);
}

/// Draws the `FontDialog` capability placeholder.
pub(crate) fn draw_font_dialog(painter: &mut Painter<'_, '_>, spec: &WidgetSpec, rect: Rect) {
    let detail = spec
        .font_dialog_data
        .as_ref()
        .map(|data| {
            format!(
                "initial {} {:.0}pt",
                data.initial.family, data.initial.size_pt
            )
        })
        .unwrap_or_else(|| "no initial font".to_owned());
    draw_capability_placeholder(painter, spec, rect, "FontDialog", &detail);
}
