//! Menu surfaces: the window menu bar and the context-menu hint row.
//!
//! Menus are a real mapping on this lane: every attached menu renders its
//! items as text inside the window instead of being silently dropped.

use native_gui_core::{Color, LabelAlignment, MenuId, WidgetId};

use crate::grid::CellStyle;
use crate::render::{fit, Painter, Rect};
use crate::{TuiMenu, TuiMenuItem};

const MENU_BAR_BG: Color = Color::rgb(0x26, 0x32, 0x38);
const MENU_BAR_FG: Color = Color::rgb(0xe6, 0xed, 0xf3);

/// Draws the attached menu bar for `window_id`; returns true when it drew.
pub(crate) fn draw_menu_bar(
    painter: &mut Painter<'_, '_>,
    rect: Rect,
    window_id: WidgetId,
) -> bool {
    if rect.is_empty() {
        return false;
    }
    let Some(menu_ids) = painter.ctx.window_menus.get(&window_id).cloned() else {
        return false;
    };
    if menu_ids.is_empty() {
        return false;
    }
    let entries: Vec<String> = menu_ids
        .iter()
        .map(|menu_id| menu_label(painter.ctx.menus.get(menu_id), *menu_id))
        .collect();
    let style = CellStyle::new(MENU_BAR_FG, MENU_BAR_BG);
    painter.fill(rect, style);
    painter.put_clipped(
        rect,
        rect.row,
        rect.col + 1,
        &fit(&entries.join("  "), rect.width.saturating_sub(2)),
        style.with_bold(true),
    );
    true
}

/// Draws a context-menu hint for `window_id` (or a descendant); returns true
/// when a menu was found and a row was used.
pub(crate) fn draw_context_hint(
    painter: &mut Painter<'_, '_>,
    rect: Rect,
    window_id: WidgetId,
) -> bool {
    if rect.is_empty() {
        return false;
    }
    let Some(menu_id) = find_context_menu(painter, window_id) else {
        return false;
    };
    let label = menu_label(painter.ctx.menus.get(&menu_id), menu_id);
    let text = format!("context menu: {label}");
    let style = painter.muted_style(
        painter
            .ctx
            .widgets
            .get(&window_id)
            .expect("window must exist while rendering"),
    );
    painter.put_line(
        rect,
        0,
        &fit(&text, rect.width),
        style,
        LabelAlignment::Left,
    );
    true
}

fn find_context_menu(painter: &Painter<'_, '_>, root: WidgetId) -> Option<MenuId> {
    let mut stack = vec![root];
    while let Some(id) = stack.pop() {
        if let Some(menu_id) = painter.ctx.context_menus.get(&id) {
            return Some(*menu_id);
        }
        if let Some(children) = painter.ctx.children.get(&id) {
            stack.extend(children.iter().copied());
        }
    }
    None
}

fn menu_label(menu: Option<&TuiMenu>, menu_id: MenuId) -> String {
    let Some(menu) = menu else {
        return format!("Menu {}", menu_id.get());
    };
    let mut entries: Vec<String> = Vec::new();
    for submenu in &menu.submenus {
        entries.push(strip_mnemonic(&submenu.text));
    }
    for item in &menu.items {
        entries.push(item_label(item));
    }
    if entries.is_empty() {
        format!("Menu {}", menu_id.get())
    } else {
        entries.join(" | ")
    }
}

fn item_label(item: &TuiMenuItem) -> String {
    let text = strip_mnemonic(&item.text);
    match &item.shortcut {
        Some(shortcut) => format!("{text} [{shortcut}]"),
        None => text,
    }
}

/// Removes Win32-style `&` access-key markers (`&File` -> `File`, `&&` ->
/// `&`). The cell grid has no underline to show the access key, so printing
/// the marker leaked `&FILE | &EDIT | &VIEW` into the CSV capture.
pub(crate) fn strip_mnemonic(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '&' {
            if chars.peek() == Some(&'&') {
                chars.next();
                out.push('&');
            }
            continue;
        }
        out.push(ch);
    }
    out
}
