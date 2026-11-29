//! Picker-family renderers.
//!
//! `DatePicker`, `ColorDialog`, and `FontDialog` provide real cell-grid controls
//! and standard platform affordances (RFC CAP-029).
//! The OS dialog `FileChooserDialog` remains a capability placeholder on headless TUI.

use native_gui_core::{Color, FileChooserMode, LabelAlignment, WidgetSpec};

use crate::grid::CellStyle;
use crate::render::{fit, Painter, Rect, MUTED_FG};
use crate::widgets::basic::{BUTTON_BG, BUTTON_FG};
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

pub(crate) fn compact_file_chooser_action(spec: &WidgetSpec) -> &str {
    spec.text
        .as_deref()
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .unwrap_or(match spec.file_chooser_mode {
            FileChooserMode::OpenFile => "Open file",
            FileChooserMode::SaveFile => "Save file",
            FileChooserMode::PickFolder => "Choose folder",
        })
}

/// Formats a compact 1-2 row file picker badge that preserves action context and TUI disclosure.
pub(crate) fn format_compact_file_chooser_badge(spec: &WidgetSpec, width: usize) -> String {
    let action = compact_file_chooser_action(spec);
    let spaced = format!("[ {action} (TUI) ]");
    if spaced.chars().count() <= width {
        return spaced;
    }
    let tight = format!("[{action} (TUI)]");
    if tight.chars().count() <= width {
        return tight;
    }
    // Preserve the `(TUI)]` suffix whenever width >= 10 instead of cutting off at a hyphen.
    if width >= 10 {
        let short = fit(action, width.saturating_sub(7));
        return format!("[{short} (TUI)]");
    }
    fit(&tight, width)
}

/// Draws the `FileChooserDialog` capability placeholder.
pub(crate) fn draw_file_chooser(painter: &mut Painter<'_, '_>, spec: &WidgetSpec, rect: Rect) {
    if rect.is_empty() {
        return;
    }
    let detail = format!("mode: {:?}", spec.file_chooser_mode);
    // Tall dialog slots (>= 4 rows, including catalog views and contract §8 tests)
    // keep the multi-line capability refusal verbatim.
    if rect.height >= 4 {
        draw_capability_placeholder(painter, spec, rect, "FileChooserDialog", &detail);
        return;
    }
    let base = painter.style_for(spec);
    if rect.height == 3 {
        // Three-row inline slots (e.g. batch renamer) only have one inner line:
        // avoid exposing raw `FileChooserDialog -` and keep literal TUI + placeholder text.
        painter.fill(rect, base);
        let border = CellStyle::new(MUTED_FG, base.bg);
        painter.draw_box(rect, border, None);
        let inner = rect.inset(1);
        if !inner.is_empty() {
            let full = "File picker - unsupported on TUI [degraded capability placeholder]";
            let compact = "File picker (TUI) [degraded capability placeholder]";
            let line = if full.chars().count() <= inner.width {
                full.to_owned()
            } else {
                fit(compact, inner.width)
            };
            painter.put_line(inner, 0, &line, base.with_bold(true), LabelAlignment::Left);
        }
        return;
    }
    // One- or two-row inline toolbar slots show the action context + explicit TUI badge.
    let style = CellStyle::new(BUTTON_FG, BUTTON_BG).with_bold(true);
    painter.fill(rect, style);
    let badge = format_compact_file_chooser_badge(spec, rect.width);
    let row = rect.row + rect.height.saturating_sub(1) / 2;
    painter.put_str(row, rect.col, &badge, style, rect.width);
}

/// 16 standard ANSI colors for the terminal color palette grid.
const ANSI_16_PALETTE: [(u8, &str, Color); 16] = [
    (0, "Blk", Color::rgb(0x00, 0x00, 0x00)),
    (1, "Red", Color::rgb(0xaa, 0x00, 0x00)),
    (2, "Grn", Color::rgb(0x00, 0xaa, 0x00)),
    (3, "Yel", Color::rgb(0xaa, 0x55, 0x00)),
    (4, "Blu", Color::rgb(0x00, 0x00, 0xaa)),
    (5, "Mag", Color::rgb(0xaa, 0x00, 0xaa)),
    (6, "Cyn", Color::rgb(0x00, 0xaa, 0xaa)),
    (7, "Whi", Color::rgb(0xaa, 0xaa, 0xaa)),
    (8, "Gry", Color::rgb(0x55, 0x55, 0x55)),
    (9, "BRed", Color::rgb(0xff, 0x55, 0x55)),
    (10, "BGrn", Color::rgb(0x55, 0xff, 0x55)),
    (11, "BYel", Color::rgb(0xff, 0xff, 0x55)),
    (12, "BBlu", Color::rgb(0x55, 0x55, 0xff)),
    (13, "BMag", Color::rgb(0xff, 0x55, 0xff)),
    (14, "BCyn", Color::rgb(0x55, 0xff, 0xff)),
    (15, "BWhi", Color::rgb(0xff, 0xff, 0xff)),
];

/// Draws the `ColorDialog` standard terminal affordance (16-color ANSI grid, RFC CAP-029 §3.1).
pub(crate) fn draw_color_dialog(painter: &mut Painter<'_, '_>, spec: &WidgetSpec, rect: Rect) {
    if rect.is_empty() {
        return;
    }
    let base = painter.style_for(spec);
    painter.fill(rect, base);

    // If rect is very small/narrow, render a compact inline badge
    if rect.height < 4 || rect.width < 32 {
        let label = spec
            .color_dialog_data
            .as_ref()
            .map(|d| {
                format!(
                    "[Color: #{:02X}{:02X}{:02X} ANSI-16]",
                    d.initial.r, d.initial.g, d.initial.b
                )
            })
            .unwrap_or_else(|| "[Color: ANSI 16 Palette]".to_owned());
        painter.put_line(
            rect,
            rect.height.saturating_sub(1) / 2,
            &fit(&label, rect.width),
            base,
            LabelAlignment::Left,
        );
        return;
    }

    let border = CellStyle::new(MUTED_FG, base.bg);
    painter.draw_box(rect, border, Some("ColorDialog (ANSI 16)"));

    let inner = rect.inset(1);
    if inner.is_empty() {
        return;
    }

    // 4 columns x 4 rows layout:
    // Col 0: 0..4, Col 1: 4..8, Col 2: 8..12, Col 3: 12..16
    let col_width = 11;
    for col_idx in 0..4 {
        for row_idx in 0..4 {
            if row_idx >= inner.height {
                break;
            }
            let color_idx = col_idx * 4 + row_idx;
            if color_idx < ANSI_16_PALETTE.len() {
                let (id, name, color) = ANSI_16_PALETTE[color_idx];
                let col_start = col_idx * col_width;
                if col_start + 10 <= inner.width {
                    painter.put_clipped(
                        inner,
                        inner.row + row_idx,
                        inner.col + col_start,
                        "[",
                        base,
                    );
                    painter.put_clipped(
                        inner,
                        inner.row + row_idx,
                        inner.col + col_start + 1,
                        "■",
                        base.with_fg(color),
                    );
                    painter.put_clipped(
                        inner,
                        inner.row + row_idx,
                        inner.col + col_start + 2,
                        &format!(" {id:>2}:{name:<4}]"),
                        base,
                    );
                }
            }
        }
    }

    // Status / instructions footer if room permits
    if inner.height > 4 {
        let status = spec
            .color_dialog_data
            .as_ref()
            .map(|d| {
                format!(
                    "Selected: #{:02X}{:02X}{:02X}  Enter: OK  Esc: Cancel",
                    d.initial.r, d.initial.g, d.initial.b
                )
            })
            .unwrap_or_else(|| "Enter: Select  Esc: Cancel".to_owned());
        painter.put_line(
            inner,
            inner.height - 1,
            &fit(&status, inner.width),
            base.with_fg(MUTED_FG),
            LabelAlignment::Left,
        );
    }
}

/// Draws the `FontDialog` standard terminal affordance (typographic attribute toggles, RFC CAP-029 §3.2).
pub(crate) fn draw_font_dialog(painter: &mut Painter<'_, '_>, spec: &WidgetSpec, rect: Rect) {
    if rect.is_empty() {
        return;
    }
    let base = painter.style_for(spec);
    painter.fill(rect, base);

    // If rect is very small/narrow, render a compact inline badge
    if rect.height < 4 || rect.width < 32 {
        let label = spec
            .font_dialog_data
            .as_ref()
            .map(|d| {
                format!(
                    "[Font: {} {:.0}pt (TTY)]",
                    d.initial.family, d.initial.size_pt
                )
            })
            .unwrap_or_else(|| "[Font: Monospace (TTY)]".to_owned());
        painter.put_line(
            rect,
            rect.height.saturating_sub(1) / 2,
            &fit(&label, rect.width),
            base,
            LabelAlignment::Left,
        );
        return;
    }

    let border = CellStyle::new(MUTED_FG, base.bg);
    painter.draw_box(rect, border, Some("FontDialog & Style (TTY)"));

    let inner = rect.inset(1);
    if inner.is_empty() {
        return;
    }

    // Row 0: Bold & Italic
    if inner.height > 0 {
        painter.put_clipped(inner, inner.row, inner.col, "[X] ", base);
        painter.put_clipped(
            inner,
            inner.row,
            inner.col + 4,
            "Bold / Bright",
            base.with_bold(true),
        );
        if inner.width >= 36 {
            painter.put_clipped(inner, inner.row, inner.col + 22, "[ ] Italic", base);
        }
    }

    // Row 1: Dim & Underline
    if inner.height > 1 {
        painter.put_clipped(
            inner,
            inner.row + 1,
            inner.col,
            "[ ] Dim / Faint",
            base.with_fg(MUTED_FG),
        );
        if inner.width >= 36 {
            painter.put_clipped(inner, inner.row + 1, inner.col + 22, "[X] ", base);
            painter.put_clipped(
                inner,
                inner.row + 1,
                inner.col + 26,
                "Underline",
                base.with_underline(true),
            );
        }
    }

    // Row 2: Inverted & Strikethrough
    if inner.height > 2 {
        painter.put_clipped(inner, inner.row + 2, inner.col, "[ ] Inverted", base);
        if inner.width >= 36 {
            painter.put_clipped(inner, inner.row + 2, inner.col + 22, "[ ] Reverse", base);
        }
    }

    // Row 3: Font family & cell size
    if inner.height > 3 {
        let family = spec
            .font_dialog_data
            .as_ref()
            .map(|d| format!("Family: {} (Monospace TTY 8x16)", d.initial.family))
            .unwrap_or_else(|| "Family: Monospace Terminal (8x16)".to_owned());
        painter.put_line(
            inner,
            3,
            &fit(&family, inner.width),
            base.with_fg(MUTED_FG),
            LabelAlignment::Left,
        );
    }

    // Row 4: Instructions footer if room permits
    if inner.height > 4 {
        painter.put_line(
            inner,
            inner.height - 1,
            &fit("Enter: Apply   Esc: Dismiss", inner.width),
            base.with_fg(MUTED_FG),
            LabelAlignment::Left,
        );
    }
}
