//! GPUI data-grid comparator (B-1650).
//!
//! A sticky header row plus `uniform_list`, the list GPUI's own `data_table`
//! example and Zed use for long lists; it only builds the rows in view.
//! Cells are 120x24 with 12 px Segoe UI on white. Mouse down selects the
//! row, F2 opens an editor over the clicked cell, Enter commits and Escape
//! cancels. GPUI's core crate ships no text-input widget (Zed's editor is a
//! separate crate), so the editor here is a small in-cell one: a bordered
//! box with the text selected, which typing replaces and Backspace trims.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[path = "../../grid_dataset.rs"]
mod grid_dataset;

use gpui::{
    div, prelude::*, px, rgb, size, uniform_list, App, Application, Bounds, Context, FocusHandle,
    KeyDownEvent, MouseButton, SharedString, TitlebarOptions, Window, WindowBounds, WindowOptions,
};
use std::ops::Range;

struct Editing {
    row: usize,
    col: usize,
    text: String,
    all_selected: bool,
}

struct Grid {
    rows: Vec<[SharedString; 8]>,
    selected: Option<(usize, usize)>,
    editing: Option<Editing>,
    focus: FocusHandle,
}

const CELL_W: f32 = grid_dataset::COL_WIDTH as f32;
const CELL_H: f32 = grid_dataset::ROW_HEIGHT as f32;

impl Grid {
    fn on_key(&mut self, event: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        let key = event.keystroke.key.as_str();
        if let Some(edit) = self.editing.as_mut() {
            match key {
                "escape" => self.editing = None,
                "enter" => {
                    let edit = self.editing.take().expect("editing");
                    self.rows[edit.row][edit.col] = edit.text.into();
                }
                "backspace" => {
                    if edit.all_selected {
                        edit.text.clear();
                    } else {
                        edit.text.pop();
                    }
                    edit.all_selected = false;
                }
                _ => {
                    if let Some(ch) = event.keystroke.key_char.as_ref() {
                        if edit.all_selected {
                            edit.text.clear();
                        }
                        edit.text.push_str(ch);
                        edit.all_selected = false;
                    }
                }
            }
            cx.notify();
            return;
        }
        if key == "f2" {
            if let Some((row, col)) = self.selected {
                self.editing = Some(Editing {
                    row,
                    col,
                    text: self.rows[row][col].to_string(),
                    all_selected: true,
                });
                cx.notify();
            }
        }
    }

    fn render_rows(&mut self, range: Range<usize>, cx: &mut Context<Self>) -> Vec<gpui::AnyElement> {
        let mut out = Vec::with_capacity(range.len());
        for r in range {
            let selected = self.selected.map(|(sr, _)| sr) == Some(r);
            let mut row = div()
                .flex()
                .flex_row()
                .h(px(CELL_H))
                .bg(if selected { rgb(0xb3d7ff) } else { rgb(0xffffff) });
            for c in 0..8 {
                let editing = self
                    .editing
                    .as_ref()
                    .filter(|e| e.row == r && e.col == c);
                let cell = div()
                    .w(px(CELL_W))
                    .h(px(CELL_H))
                    .flex_shrink_0()
                    .border_r_1()
                    .border_b_1()
                    .border_color(rgb(0xd9d9d9))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _event, window, cx| {
                            if this.editing.is_none() {
                                this.selected = Some((r, c));
                                window.focus(&this.focus);
                                cx.notify();
                            }
                        }),
                    );
                let cell = match editing {
                    Some(edit) => cell.child(
                        div()
                            .size_full()
                            .bg(rgb(0xffffff))
                            .border_1()
                            .border_color(rgb(0x000000))
                            .px(px(3.))
                            .flex()
                            .items_center()
                            .child(
                                div()
                                    .when(edit.all_selected, |d| {
                                        d.bg(rgb(0x0078d7)).text_color(rgb(0xffffff))
                                    })
                                    .child(SharedString::from(edit.text.clone())),
                            ),
                    ),
                    None => cell
                        .px(px(4.))
                        .flex()
                        .items_center()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .child(self.rows[r][c].clone()),
                };
                row = row.child(cell);
            }
            out.push(row.into_any_element());
        }
        out
    }
}

impl Render for Grid {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_key))
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(0xffffff))
            .text_color(rgb(0x000000))
            .font_family("Segoe UI")
            .text_size(px(grid_dataset::FONT_PX as f32))
            .child(
                div().flex().flex_row().h(px(CELL_H)).bg(rgb(0xf0f0f0)).children(
                    grid_dataset::COLUMNS.iter().map(|name| {
                        div()
                            .w(px(CELL_W))
                            .h(px(CELL_H))
                            .flex_shrink_0()
                            .px(px(4.))
                            .flex()
                            .items_center()
                            .border_r_1()
                            .border_b_1()
                            .border_color(rgb(0xd9d9d9))
                            .child(*name)
                    }),
                ),
            )
            .child(
                uniform_list(
                    "rows",
                    self.rows.len(),
                    cx.processor(|this, range: Range<usize>, _window, cx| this.render_rows(range, cx)),
                )
                .flex_1(),
            )
    }
}

fn main() {
    let count = grid_dataset::row_count_from_args();
    let data = grid_dataset::rows(count);
    let title = format!(
        "{} {count} {}",
        grid_dataset::WINDOW_TITLE,
        grid_dataset::dataset_digest(&data)
    );
    let rows: Vec<[SharedString; 8]> = data
        .into_iter()
        .map(|row| row.map(SharedString::from))
        .collect();
    Application::new().run(move |cx: &mut App| {
        let bounds = Bounds::centered(
            None,
            size(
                px(grid_dataset::WINDOW_WIDTH as f32),
                px(grid_dataset::WINDOW_HEIGHT as f32),
            ),
            cx,
        );
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some(title.into()),
                    ..Default::default()
                }),
                focus: true,
                is_resizable: false,
                ..Default::default()
            },
            move |window, cx| {
                cx.new(|cx| {
                    let focus = cx.focus_handle();
                    window.focus(&focus);
                    Grid {
                        rows,
                        selected: None,
                        editing: None,
                        focus,
                    }
                })
            },
        )
        .expect("open window");
        cx.activate(true);
    });
}
