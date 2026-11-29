//! Calendar planner built from the existing DatePicker and collection controls.
//!
//! `NATIVE_GUI_SHOWCASE_LIST=1` prints the documented actions;
//! `NATIVE_GUI_SHOWCASE_STEP=<id>` starts in that action's result state (B-1676).

#![cfg_attr(
    not(any(
        all(target_os = "linux", feature = "gtk-backend"),
        all(target_os = "windows", feature = "windows-backend"),
        all(target_os = "macos", feature = "cocoa-backend"),
        all(target_arch = "wasm32", feature = "web-backend"),
        all(not(target_arch = "wasm32"), feature = "tui-backend"),
    )),
    allow(dead_code)
)]

#[path = "common/calendar_planner_core.rs"]
mod calendar_planner_core;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
#[path = "common/platform_backend.rs"]
mod platform_backend;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
#[path = "common/showcase.rs"]
#[allow(dead_code)]
mod showcase;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
#[path = "common/showcase_forms.rs"]
mod showcase_forms;

use calendar_planner_core::CalendarPlanner;
use native_gui::app::{App, AppFlow};
use native_gui::{
    Backend, ContainerDirection, GuiResult, IconRole, LabelWrap, MenuItemId, Ui, UiEvent, WidgetId,
    WidgetKind,
};
use std::path::PathBuf;

#[derive(Clone, Copy)]
struct PlannerMenuIds {
    mi_save: MenuItemId,
    mi_exit: MenuItemId,
    mi_add: MenuItemId,
    mi_delete: MenuItemId,
    mi_about: MenuItemId,
}

#[derive(Clone, Copy)]
struct Ids {
    window: WidgetId,
    date: WidgetId,
    title: WidgetId,
    notes: WidgetId,
    time: WidgetId,
    import_ics: WidgetId,
    export_ics: WidgetId,
    rows: WidgetId,
    add: WidgetId,
    delete: WidgetId,
    save: WidgetId,
    status: WidgetId,
    menu: PlannerMenuIds,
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
    ui.set_size(window, 640, 520)?;
    ui.set_min_size(window, 540, 420)?;

    let root = ui.create(WidgetKind::Container, None)?;
    ui.set_container_direction(root, ContainerDirection::Vertical)?;
    ui.set_flex_grow(root, 1.0)?;
    ui.attach(window, root)?;

    let date = ui.create(WidgetKind::DatePicker, None)?;
    ui.attach(root, date)?;
    ui.set_position(date, 20, 20)?;
    ui.set_size(date, 160, 28)?;
    ui.set_min_size(date, 160, 28)?;
    ui.set_date_value(date, planner.selected_date())?;
    let title = ui.create(WidgetKind::TextInput, Some(""))?;
    ui.attach(root, title)?;
    ui.set_position(title, 200, 20)?;
    ui.set_size(title, 400, 28)?;
    ui.set_min_size(title, 400, 28)?;
    ui.set_placeholder_text(title, "Appointment title")?;
    let notes = ui.create(WidgetKind::TextInput, Some(""))?;
    ui.attach(root, notes)?;
    ui.set_position(notes, 20, 60)?;
    ui.set_size(notes, 580, 28)?;
    ui.set_min_size(notes, 580, 28)?;
    ui.set_placeholder_text(notes, "Notes")?;
    let time = ui.create(WidgetKind::TextInput, Some(""))?;
    ui.set_accessible_name(time, "Time HH:MM (empty for all day)")?;
    ui.attach(root, time)?;
    ui.set_position(time, 20, 100)?;
    ui.set_size(time, 160, 28)?;
    ui.set_min_size(time, 160, 28)?;
    ui.set_placeholder_text(time, "HH:MM or all day")?;
    ui.set_tooltip(time, "Time HH:MM, e.g. 14:30; blank means all day")?;
    let import_ics = ui.create(WidgetKind::FileChooserDialog, Some("Import ICS"))?;
    ui.set_file_chooser_mode(import_ics, native_gui::FileChooserMode::OpenFile)?;
    ui.attach(root, import_ics)?;
    ui.set_position(import_ics, 200, 100)?;
    ui.set_size(import_ics, 160, 28)?;
    ui.set_min_size(import_ics, 160, 28)?;
    ui.set_icon(import_ics, Some(IconRole::Open))?;
    let export_ics = ui.create(WidgetKind::FileChooserDialog, Some("Export ICS"))?;
    ui.set_file_chooser_mode(export_ics, native_gui::FileChooserMode::SaveFile)?;
    ui.attach(root, export_ics)?;
    ui.set_position(export_ics, 380, 100)?;
    ui.set_size(export_ics, 160, 28)?;
    ui.set_min_size(export_ics, 160, 28)?;
    ui.set_icon(export_ics, Some(IconRole::Save))?;
    let rows = ui.create(WidgetKind::DataList, None)?;
    ui.set_accessible_name(rows, "Events")?;
    ui.attach(root, rows)?;
    ui.set_position(rows, 20, 140)?;
    ui.set_min_size(rows, 420, 120)?;
    ui.set_flex_grow(rows, 1.0)?;
    let add = ui.create(WidgetKind::Button, Some("Add or update"))?;
    ui.attach(root, add)?;
    ui.set_position(add, 20, 436)?;
    ui.set_min_size(add, 140, 32)?;
    ui.set_icon(add, Some(IconRole::New))?;
    let delete = ui.create(WidgetKind::Button, Some("Delete selected"))?;
    ui.attach(root, delete)?;
    ui.set_position(delete, 170, 436)?;
    ui.set_min_size(delete, 140, 32)?;
    // ARTPROV-UI-005 (B-586): native art beside the verb labels.
    ui.set_icon(delete, Some(IconRole::Delete))?;
    let save = ui.create(WidgetKind::Button, Some("Save"))?;
    ui.attach(root, save)?;
    ui.set_position(save, 320, 436)?;
    ui.set_min_size(save, 100, 32)?;
    ui.set_icon(save, Some(IconRole::Save))?;
    let status = ui.create(WidgetKind::Label, Some(""))?;
    ui.attach(root, status)?;
    ui.set_position(status, 20, 476)?;
    ui.set_min_size(status, 420, 24)?;
    let _ = ui.set_label_wrap(status, LabelWrap::Word);
    ui.set_layout_root(window)?;

    let menu_bar = ui.create_menu()?;
    let file = ui.add_submenu(menu_bar, "File")?;
    let mi_save = ui.add_menu_item_with_shortcut(file, "Save", Some("Ctrl+S"))?;
    let mi_exit = ui.add_menu_item_with_shortcut(file, "Exit", Some("Ctrl+Q"))?;
    let edit = ui.add_submenu(menu_bar, "Edit")?;
    let mi_add = ui.add_menu_item_with_shortcut(edit, "Add / Update", Some("Ctrl+N"))?;
    let mi_delete = ui.add_menu_item_with_shortcut(edit, "Delete Selected", Some("Delete"))?;
    let help = ui.add_submenu(menu_bar, "Help")?;
    let mi_about = ui.add_menu_item(help, "About Calendar Planner")?;
    ui.attach_menu_to_window(window, menu_bar)?;
    // B-878 / B-1303: re-apply size after attaching menu so the client area
    // is not reduced by the menu bar height on Win32.
    ui.set_size(window, 640, 520)?;

    let menu = PlannerMenuIds {
        mi_save,
        mi_exit,
        mi_add,
        mi_delete,
        mi_about,
    };

    Ok(Ids {
        window,
        date,
        title,
        notes,
        time,
        import_ics,
        export_ics,
        rows,
        add,
        delete,
        save,
        status,
        menu,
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
    let _ = ui.set_menu_item_enabled(ids.menu.mi_save, planner.is_dirty());
    let _ = ui.set_menu_item_enabled(ids.menu.mi_delete, planner.selected_id().is_some());
}

fn relayout<B: Backend>(ui: &mut Ui<B>, ids: Ids, width: i32, height: i32) {
    let content_width = (width - 40).max(420);
    let rows_height = (height - 236).max(120);

    let _ = ui.set_position(ids.date, 20, 20);
    let _ = ui.set_size(ids.date, 160, 28);

    let _ = ui.set_position(ids.title, 200, 20);
    let _ = ui.set_size(ids.title, (content_width - 180).max(240), 28);

    let _ = ui.set_position(ids.notes, 20, 60);
    let _ = ui.set_size(ids.notes, content_width, 28);

    let _ = ui.set_position(ids.time, 20, 100);
    let _ = ui.set_size(ids.time, 160, 28);

    let _ = ui.set_position(ids.import_ics, 200, 100);
    let _ = ui.set_size(ids.import_ics, 160, 28);

    let _ = ui.set_position(ids.export_ics, 380, 100);
    let _ = ui.set_size(ids.export_ics, 160, 28);

    let _ = ui.set_position(ids.rows, 20, 140);
    let _ = ui.set_size(ids.rows, content_width, rows_height);

    let button_y = 140 + rows_height + 12;
    let _ = ui.set_position(ids.add, 20, button_y);
    let _ = ui.set_size(ids.add, 140, 32);
    let _ = ui.set_position(ids.delete, 170, button_y);
    let _ = ui.set_size(ids.delete, 140, 32);
    let _ = ui.set_position(ids.save, 320, button_y);
    let _ = ui.set_size(ids.save, 100, 32);

    let status_y = button_y + 40;
    let _ = ui.set_position(ids.status, 20, status_y);
    let _ = ui.set_size(ids.status, content_width, 24);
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
        relayout(ui, ids, 640, 520);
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
            UiEvent::SelectionChanged {
                widget_id,
                selected: Some(path),
                ..
            } if widget_id == ids.import_ics => match std::fs::read_to_string(path) {
                Ok(text) => {
                    if let Err(e) = self.planner.import_ics(&text) {
                        self.planner.message = e.to_string();
                    }
                }
                Err(e) => self.planner.message = e.to_string(),
            },
            UiEvent::SelectionChanged {
                widget_id,
                selected: Some(path),
                ..
            } if widget_id == ids.export_ics => {
                self.planner.message = match std::fs::write(path, self.planner.export_ics()) {
                    Ok(()) => "Exported ICS".into(),
                    Err(e) => e.to_string(),
                };
            }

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
                } else if let Some(a) = self.planner.visible().get(index) {
                    ui.set_text(ids.title, &a.title)?;
                    ui.set_text(ids.notes, &a.notes)?;
                    ui.set_text(ids.time, &a.time)?;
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
                let time = ui
                    .widget(ids.time)
                    .and_then(|s| s.text.clone())
                    .unwrap_or_default();
                if title.trim().is_empty() {
                    self.planner.message = "Enter an appointment title".to_owned();
                } else {
                    let outcome =
                        self.planner
                            .upsert_timed(title.trim(), notes.trim(), time.trim());
                    if let Err(error) = outcome {
                        self.planner.message = error.to_string();
                    } else {
                        let _ = ui.set_text(ids.title, "");
                        let _ = ui.set_text(ids.notes, "");
                        let _ = ui.set_text(ids.time, "");
                    }
                }
            }
            UiEvent::Clicked { widget_id } if widget_id == ids.delete => {
                // A deleted appointment must not stay in the editor, where
                // "Add or update" would quietly re-create it.
                match self.planner.remove_selected() {
                    Ok(()) => {
                        let _ = ui.set_text(ids.title, "");
                        let _ = ui.set_text(ids.notes, "");
                        let _ = ui.set_text(ids.time, "");
                    }
                    Err(error) => self.planner.message = error.to_string(),
                }
            }
            UiEvent::Clicked { widget_id } if widget_id == ids.save => {
                if let Err(error) = self.planner.save_to(&self.path) {
                    self.planner.message = format!("Save failed: {error}");
                }
            }
            UiEvent::MenuItemSelected { item_id, .. } => {
                let menu = ids.menu;
                if item_id == menu.mi_save {
                    if let Err(error) = self.planner.save_to(&self.path) {
                        self.planner.message = format!("Save failed: {error}");
                    }
                } else if item_id == menu.mi_exit {
                    return Ok(AppFlow::Exit);
                } else if item_id == menu.mi_add {
                    let title = ui
                        .widget(ids.title)
                        .and_then(|spec| spec.text.clone())
                        .unwrap_or_default();
                    let notes = ui
                        .widget(ids.notes)
                        .and_then(|spec| spec.text.clone())
                        .unwrap_or_default();
                    let time = ui
                        .widget(ids.time)
                        .and_then(|s| s.text.clone())
                        .unwrap_or_default();
                    if title.trim().is_empty() {
                        self.planner.message = "Enter an appointment title".to_owned();
                    } else {
                        let outcome =
                            self.planner
                                .upsert_timed(title.trim(), notes.trim(), time.trim());
                        if let Err(error) = outcome {
                            self.planner.message = error.to_string();
                        } else {
                            let _ = ui.set_text(ids.title, "");
                            let _ = ui.set_text(ids.notes, "");
                            let _ = ui.set_text(ids.time, "");
                        }
                    }
                } else if item_id == menu.mi_delete {
                    if let Err(error) = self.planner.remove_selected() {
                        self.planner.message = error.to_string();
                    }
                } else if item_id == menu.mi_about {
                    self.planner.message = "Calendar Planner v1.0 — Native GUI".to_owned();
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

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
fn main() -> GuiResult<()> {
    let tour = showcase_forms::calendar_planner_tour();
    if matches!(showcase::mode_from_env(), showcase::Mode::List) {
        showcase::print_step_ids(&tour);
        return Ok(());
    }
    if matches!(showcase::mode_from_env(), showcase::Mode::Step(_)) {
        return platform_backend::run_app(
            "NativeGuiRsCalendarPlanner",
            "Calendar Planner",
            showcase::Showcased::from_env(showcase_forms::ShowcaseCalendarPlannerApp::new(), tour),
        );
    }
    platform_backend::run_app(
        "NativeGuiRsCalendarPlanner",
        "Calendar Planner",
        PlannerApp::new(),
    )
}

#[cfg(not(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
)))]
fn main() -> GuiResult<()> {
    eprintln!("Requires --features gtk-backend, windows-backend, cocoa-backend or tui-backend");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use native_gui::backend::mock::MockBackend;
    use native_gui::MenuId;

    #[test]
    fn calendar_planner_paired_menu_bar_and_actions() {
        let mut ui = Ui::new(MockBackend::default());
        let mut app = PlannerApp::new();
        let window = app.build(&mut ui).unwrap();
        assert!(ui.widget(window).is_some());
        let ids = app.ids.unwrap();

        // Menu bar has File, Edit, Help submenus attached
        assert!(
            ui.backend().menus.len() >= 3,
            "menu bar and submenus attached"
        );
        assert_eq!(
            ui.backend()
                .menu_shortcuts
                .get(&ids.menu.mi_save)
                .map(String::as_str),
            Some("Ctrl+S")
        );
        assert_eq!(
            ui.backend()
                .menu_shortcuts
                .get(&ids.menu.mi_add)
                .map(String::as_str),
            Some("Ctrl+N")
        );
        assert_eq!(
            ui.backend()
                .menu_shortcuts
                .get(&ids.menu.mi_delete)
                .map(String::as_str),
            Some("Delete")
        );

        // Edit menu Add / Update triggers appointment addition
        ui.set_text(ids.title, "Team Standup").unwrap();
        ui.set_text(ids.notes, "Room 101").unwrap();
        let flow = app
            .update(
                &mut ui,
                UiEvent::MenuItemSelected {
                    menu_id: MenuId(0),
                    item_id: ids.menu.mi_add,
                },
            )
            .unwrap();
        assert_eq!(flow, AppFlow::Continue);
        assert_eq!(app.planner.appointments().len(), 1);
        assert_eq!(app.planner.appointments()[0].title, "Team Standup");

        // Menu Save persists dirty appointment
        let tmp = std::env::temp_dir().join(format!("test-cal-{}.tsv", std::process::id()));
        app.path = tmp.clone();
        let flow = app
            .update(
                &mut ui,
                UiEvent::MenuItemSelected {
                    menu_id: MenuId(0),
                    item_id: ids.menu.mi_save,
                },
            )
            .unwrap();
        assert_eq!(flow, AppFlow::Continue);
        assert!(!app.planner.is_dirty());
        let _ = std::fs::remove_file(tmp);

        // Menu Exit returns AppFlow::Exit
        let flow = app
            .update(
                &mut ui,
                UiEvent::MenuItemSelected {
                    menu_id: MenuId(0),
                    item_id: ids.menu.mi_exit,
                },
            )
            .unwrap();
        assert_eq!(flow, AppFlow::Exit);
    }
}

#[cfg(test)]
mod polish_tests {
    use super::*;
    use native_gui::backend::mock::MockBackend;
    #[test]
    fn timed_appointment_and_ics_picker_events() {
        let root = std::env::temp_dir().join(format!("suite-planner-ui-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let path = root.join("export.ics");
        let mut ui = Ui::new(MockBackend::default());
        let mut app = PlannerApp::new();
        let ids = build(&mut ui, &app.planner).unwrap();
        app.ids = Some(ids);
        app.path = root.join("appointments.tsv");
        ui.set_text(ids.title, "Review").unwrap();
        ui.set_text(ids.notes, "Notes").unwrap();
        ui.set_text(ids.time, "09:45").unwrap();
        app.update(&mut ui, UiEvent::Clicked { widget_id: ids.add })
            .unwrap();
        assert_eq!(app.planner.appointments()[0].time, "09:45");
        app.update(
            &mut ui,
            UiEvent::SelectionChanged {
                widget_id: ids.export_ics,
                selected: Some(path.to_string_lossy().into()),
                index: None,
            },
        )
        .unwrap();
        assert!(std::fs::read_to_string(&path).unwrap().contains("T094500"));
        app.update(
            &mut ui,
            UiEvent::SelectionChanged {
                widget_id: ids.import_ics,
                selected: Some(path.to_string_lossy().into()),
                index: None,
            },
        )
        .unwrap();
        assert_eq!(app.planner.appointments().len(), 2);
        assert_eq!(app.planner.appointments()[1].time, "09:45");
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn calendar_planner_row_controls_have_explicit_geometry() {
        let mut ui = Ui::new(MockBackend::default());
        let mut app = PlannerApp::new();
        let _ = app.build(&mut ui).unwrap();
        let ids = app.ids.unwrap();

        assert_eq!(ui.widget(ids.date).unwrap().size, Some((160, 28)));
        assert_eq!(ui.widget(ids.date).unwrap().position, Some((20, 20)));

        assert_eq!(ui.widget(ids.title).unwrap().position, Some((200, 20)));

        assert_eq!(ui.widget(ids.time).unwrap().size, Some((160, 28)));
        assert_eq!(ui.widget(ids.time).unwrap().position, Some((20, 100)));

        assert_eq!(ui.widget(ids.import_ics).unwrap().size, Some((160, 28)));
        assert_eq!(
            ui.widget(ids.import_ics).unwrap().position,
            Some((200, 100))
        );

        assert_eq!(ui.widget(ids.export_ics).unwrap().size, Some((160, 28)));
        assert_eq!(
            ui.widget(ids.export_ics).unwrap().position,
            Some((380, 100))
        );
    }
}
