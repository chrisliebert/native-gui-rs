//! iced data-grid comparator (B-1650).
//!
//! iced 0.14's `table` widget holds every row of the shared dataset inside a
//! `scrollable`. The table builds a widget for every cell (it does not
//! virtualize), which is the plain way to show a table in iced today. Cells
//! are 120x24 with 12 px Segoe UI on the light theme. Click (mouse down)
//! selects the row, F2 opens a `text_input` in the clicked cell, Enter
//! commits and Escape cancels. The header row is the table's own and
//! scrolls with the rows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[path = "../../grid_dataset.rs"]
mod grid_dataset;

use iced::keyboard::{key::Named, Key};
use iced::widget::{container, mouse_area, scrollable, table, text, text_input};
use iced::{Color, Element, Font, Length, Subscription, Task, Theme};

const EDITOR: &str = "cell-editor";
const SELECTED: Color = Color::from_rgb8(0xb3, 0xd7, 0xff);
const HEADER: Color = Color::from_rgb8(0xf0, 0xf0, 0xf0);

struct Grid {
    rows: Vec<[String; 8]>,
    title: String,
    selected: Option<(usize, usize)>,
    editing: Option<(usize, usize, String)>,
}

#[derive(Debug, Clone)]
enum Message {
    Select(usize, usize),
    BeginEdit,
    EditChanged(String),
    Commit,
    Cancel,
}

fn boot() -> Grid {
    let count = grid_dataset::row_count_from_args();
    let rows = grid_dataset::rows(count);
    let title = format!(
        "{} {count} {}",
        grid_dataset::WINDOW_TITLE,
        grid_dataset::dataset_digest(&rows)
    );
    Grid {
        rows,
        title,
        selected: None,
        editing: None,
    }
}

fn update(grid: &mut Grid, message: Message) -> Task<Message> {
    match message {
        Message::Select(r, c) => {
            if grid.editing.is_none() {
                grid.selected = Some((r, c));
            }
            Task::none()
        }
        Message::BeginEdit => {
            if let (None, Some((r, c))) = (&grid.editing, grid.selected) {
                grid.editing = Some((r, c, grid.rows[r][c].clone()));
                let id = iced::widget::Id::new(EDITOR);
                return iced::widget::operation::focus(id.clone())
                    .chain(iced::widget::operation::select_all(id));
            }
            Task::none()
        }
        Message::EditChanged(value) => {
            if let Some((_, _, text)) = grid.editing.as_mut() {
                *text = value;
            }
            Task::none()
        }
        Message::Commit => {
            if let Some((r, c, value)) = grid.editing.take() {
                grid.rows[r][c] = value;
            }
            Task::none()
        }
        Message::Cancel => {
            grid.editing = None;
            Task::none()
        }
    }
}

fn view(grid: &Grid) -> Element<'_, Message> {
    let columns = (0..8).map(|c| {
        table::column(
            container(text(grid_dataset::COLUMNS[c]).size(12))
                .width(Length::Fixed(120.0))
                .height(Length::Fixed(24.0))
                .padding([0, 4])
                .center_y(Length::Fixed(24.0))
                .style(|_| container::background(HEADER)),
            move |r: usize| -> Element<'_, Message> {
                if let Some((er, ec, value)) = &grid.editing {
                    if *er == r && *ec == c {
                        return text_input("", value)
                            .id(iced::widget::Id::new(EDITOR))
                            .size(12)
                            .padding([3, 3])
                            .width(Length::Fixed(120.0))
                            .on_input(Message::EditChanged)
                            .on_submit(Message::Commit)
                            .into();
                    }
                }
                let selected = grid.selected.map(|(sr, _)| sr) == Some(r);
                mouse_area(
                    container(text(&grid.rows[r][c]).size(12))
                        .width(Length::Fixed(120.0))
                        .padding([0, 4])
                        .center_y(Length::Fixed(24.0))
                        .style(move |_| {
                            if selected {
                                container::background(SELECTED)
                            } else {
                                container::Style::default()
                            }
                        }),
                )
                .on_press(Message::Select(r, c))
                .into()
            },
        )
        .width(Length::Fixed(120.0))
    });
    let table = table(columns, 0..grid.rows.len())
        .padding(0)
        .separator(1);
    scrollable(table)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

fn keys(event: iced::Event, _status: iced::event::Status, _window: iced::window::Id) -> Option<Message> {
    match event {
        iced::Event::Keyboard(iced::keyboard::Event::KeyPressed { key, .. }) => match key {
            Key::Named(Named::F2) => Some(Message::BeginEdit),
            Key::Named(Named::Escape) => Some(Message::Cancel),
            _ => None,
        },
        _ => None,
    }
}

fn subscription(_grid: &Grid) -> Subscription<Message> {
    iced::event::listen_with(keys)
}

fn main() -> iced::Result {
    iced::application(boot, update, view)
        .title(|grid: &Grid| grid.title.clone())
        .subscription(subscription)
        .theme(|_: &Grid| Theme::Light)
        .default_font(Font::with_name("Segoe UI"))
        .window_size((
            grid_dataset::WINDOW_WIDTH as f32,
            grid_dataset::WINDOW_HEIGHT as f32,
        ))
        .resizable(false)
        .run()
}
