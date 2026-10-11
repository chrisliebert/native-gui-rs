//! Calendar planner built from the existing DatePicker and collection controls.
#[path = "common/calendar_planner_core.rs"]
mod calendar_planner_core;

use calendar_planner_core::CalendarPlanner;
use native_gui::app::{self, App, AppFlow};
use native_gui::{Backend, ContainerDirection, GuiResult, IconRole, Ui, UiEvent, WidgetId, WidgetKind};
use std::path::PathBuf;

#[derive(Clone, Copy)]
struct Ids {
    window: WidgetId,
    date: WidgetId,
    title: WidgetId,
    notes: WidgetId,
    rows: WidgetId,
    add: WidgetId,
    delete: WidgetId,
    save: WidgetId,
    status: WidgetId,
}

struct PlannerApp {
    planner: CalendarPlanner,
    path: PathBuf,
    ids: Option<Ids>,
}

impl PlannerApp {
    fn new() -> Self {
        Self {
            planner: CalendarPlanner::default(),
            path: PathBuf::new(),
            ids: None,
        }
    }
}

fn build<B: Backend>(ui: &mut Ui<B>, planner: &CalendarPlanner) -> GuiResult<Ids> {
    let window = ui.create(WidgetKind::Window, Some("Calendar Planner"))?;
    ui.set_size(window, 640, 460)?;

    let root = ui.create(WidgetKind::Container, None)?;
    ui.set_container_direction(root, ContainerDirection::Vertical)?;
    ui.set_flex_grow(root, 1.0)?;
    ui.attach(window, root)?;

    let date = ui.create(WidgetKind::DatePicker, None)?;
    ui.attach(root, date)?;
    ui.set_position(date, 20, 20)?;
    ui.set_min_size(date, 160, 28)?;
    ui.set_date_value(date, planner.selected_date())?;
    let title = ui.create(WidgetKind::TextInput, Some("Appointment title"))?;
    ui.attach(root, title)?;
    ui.set_position(title, 200, 20)?;
    ui.set_min_size(title, 400, 28)?;
    let notes = ui.create(WidgetKind::TextInput, Some("Notes"))?;
    ui.attach(root, notes)?;
    ui.set_position(notes, 20, 60)?;
    ui.set_min_size(notes, 580, 28)?;
    let rows = ui.create(WidgetKind::DataList, None)?;
    ui.attach(root, rows)?;
    ui.set_position(rows, 20, 105)?;
    ui.set_min_size(rows, 580, 220)?;
    ui.set_flex_grow(rows, 1.0)?;
    let add = ui.create(WidgetKind::Button, Some("Add or update"))?;
    ui.attach(root, add)?;
    ui.set_position(add, 20, 345)?;
    ui.set_min_size(add, 140, 32)?;
    ui.set_icon(add, Some(IconRole::New))?;
    let delete = ui.create(WidgetKind::Button, Some("Delete selected"))?;
    ui.attach(root, delete)?;
    ui.set_position(delete, 170, 345)?;
    ui.set_min_size(delete, 140, 32)?;
    // ARTPROV-UI-005 (B-586): native art beside the verb labels.
    ui.set_icon(delete, Some(IconRole::Delete))?;
    let save = ui.create(WidgetKind::Button, Some("Save"))?;
    ui.attach(root, save)?;
    ui.set_position(save, 320, 345)?;
    ui.set_min_size(save, 100, 32)?;
    ui.set_icon(save, Some(IconRole::Save))?;
    let status = ui.create(WidgetKind::Label, Some(""))?;
    ui.attach(root, status)?;
    ui.set_position(status, 20, 395)?;
    ui.set_min_size(status, 580, 32)?;
    ui.set_layout_root(window)?;
    Ok(Ids {
        window,
        date,
        title,
        notes,
        rows,
        add,
        delete,
        save,
        status,
    })
}

fn refresh<B: Backend>(ui: &mut Ui<B>, ids: Ids, planner: &CalendarPlanner) {
    let _ = ui.set_data_list_items(ids.rows, &planner.visible_rows());
    let title = if planner.is_dirty() {
        "Calendar Planner *"
    } else {
        "Calendar Planner"
    };
    let _ = ui.set_text(ids.window, title);
    let _ = ui.set_text(ids.status, &planner.message);
}

fn relayout<B: Backend>(ui: &mut Ui<B>, ids: Ids, width: i32, height: i32) {
    let content_width = (width - 40).max(420);
    let rows_height = (height - 220).max(160);
    let _ = ui.set_size(ids.title, (content_width - 180).max(240), 28);
    let _ = ui.set_size(ids.notes, content_width, 28);
    let _ = ui.set_size(ids.rows, content_width, rows_height);
    let button_y = 105 + rows_height + 20;
    let _ = ui.set_position(ids.add, 20, button_y);
    let _ = ui.set_position(ids.delete, 170, button_y);
    let _ = ui.set_position(ids.save, 320, button_y);
    let _ = ui.set_position(ids.status, 20, button_y + 50);
    let _ = ui.set_size(ids.status, content_width, 32);
}

impl<B: Backend> App<B> for PlannerApp {
    fn build(&mut self, ui: &mut Ui<B>) -> GuiResult<WidgetId> {
        self.path = CalendarPlanner::default_path(
            &ui.app_data_dir().unwrap_or_else(|_| std::env::temp_dir()),
        );
        if let Err(error) = self.planner.load_from(&self.path) {
            self.planner.message = format!("Could not load planner: {error}");
        }
        let ids = build(ui, &self.planner)?;
        relayout(ui, ids, 640, 460);
        refresh(ui, ids, &self.planner);
        self.ids = Some(ids);
        Ok(ids.window)
    }

    fn update(&mut self, ui: &mut Ui<B>, event: UiEvent) -> GuiResult<AppFlow> {
        if matches!(event, UiEvent::WindowClosed { .. }) {
            return Ok(AppFlow::Exit);
        }
        let ids = self.ids.expect("build first");
        let mut handled = true;
        match event {
            UiEvent::DateChanged {
                widget_id,
                iso_date,
            } if widget_id == ids.date => {
                if let Err(error) = self.planner.set_selected_date(&iso_date) {
                    self.planner.message = error.to_string();
                }
            }
            UiEvent::SelectionChanged {
                widget_id,
                index: Some(index),
                ..
            } if widget_id == ids.rows => {
                if let Err(error) = self.planner.select_visible(index) {
                    self.planner.message = error.to_string();
                }
            }
            UiEvent::Clicked { widget_id } if widget_id == ids.add => {
                let title = ui
                    .widget(ids.title)
                    .and_then(|spec| spec.text.clone())
                    .unwrap_or_default();
                let notes = ui
                    .widget(ids.notes)
                    .and_then(|spec| spec.text.clone())
                    .unwrap_or_default();
                let outcome = self
                    .planner
                    .selected_id()
                    .map(|id| self.planner.edit(id, &title, &notes))
                    .unwrap_or_else(|| self.planner.add(&title, &notes).map(|_| ()));
                if let Err(error) = outcome {
                    self.planner.message = error.to_string();
                } else {
                    let _ = ui.set_text(ids.title, "");
                    let _ = ui.set_text(ids.notes, "");
                }
            }
            UiEvent::Clicked { widget_id } if widget_id == ids.delete => {
                if let Err(error) = self.planner.remove_selected() {
                    self.planner.message = error.to_string();
                }
            }
            UiEvent::Clicked { widget_id } if widget_id == ids.save => {
                if let Err(error) = self.planner.save_to(&self.path) {
                    self.planner.message = format!("Save failed: {error}");
                }
            }
            UiEvent::WindowResized { width, height, .. } if width > 0 && height > 0 => {
                relayout(ui, ids, width, height);
            }
            _ => handled = false,
        }
        if handled {
            refresh(ui, ids, &self.planner);
        }
        Ok(AppFlow::Continue)
    }
}

fn main() -> GuiResult<()> {
    if !app::has_native_backend() {
        eprintln!("Requires --features gtk-backend or windows-backend");
        return Ok(());
    }
    app::run("Calendar Planner", PlannerApp::new())
}
