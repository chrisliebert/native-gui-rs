//! The composed showcase shell: window, menu bar, toolbar, navigation,
//! content pages, event log, and status bar.
//!
//! [`build`] constructs the whole tree and returns the ids the handlers need;
//! [`handle`] applies one dispatched [`UiEvent`] and reports whether the
//! application should keep running. Both are generic over the backend so the
//! native entry point and the Mock walkthrough drive the same code.

use native_gui_rs::{
    Backend, Color, ContainerDirection, GuiResult, MenuItemId, Rgba, Routes, TaskEvent, ToolId,
    ToolSpec, ToolUpdate, ToolbarItem, Ui, UiEvent, WidgetId, WidgetKind,
};

use super::background_jobs::{self, JobSpec, JobTargets};
use super::pages::{self, PageIds};
use super::{PageId, ShowcaseState, ThemeChoice};

/// Menu item ids the shell drives.
#[derive(Debug, Clone)]
pub struct MenuIds {
    pub open: MenuItemId,
    pub quit: MenuItemId,
    pub next: MenuItemId,
    pub prev: MenuItemId,
    pub log: MenuItemId,
    pub about: MenuItemId,
    pub go: Vec<MenuItemId>,
}

/// Toolbar tool ids the shell drives.
#[derive(Debug, Clone, Copy)]
pub struct ToolIds {
    pub back: ToolId,
    pub forward: ToolId,
    pub dropdown: ToolId,
    pub comfortable: ToolId,
    pub compact: ToolId,
    pub follow: ToolId,
    pub disabled: ToolId,
}

/// Every widget id the shell works with.
#[derive(Debug, Clone)]
pub struct ShellIds {
    pub window: WidgetId,
    pub toolbar: WidgetId,
    pub nav: WidgetId,
    pub content: WidgetId,
    pub log_list: WidgetId,
    pub status: WidgetId,
    pub status_progress: WidgetId,
    pub menus: MenuIds,
    pub tools: ToolIds,
    pub pages: PageIds,
}

/// The built shell: ids plus the menu routing table.
pub struct Shell {
    pub ids: ShellIds,
    routes: Routes<ShellMessage>,
}

/// Control flow answer from [`handle`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShellFlow {
    Continue,
    Exit,
}

/// Messages the menu route table maps onto.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ShellMessage {
    SelectPage(PageId),
    NextPage,
    PrevPage,
    ToggleLog,
    Quit,
    About,
    OpenDialogs,
}

/// Builds the shell and every page, applies the requested theme, and shows
/// the window.
pub fn build<B: Backend>(ui: &mut Ui<B>, state: &mut ShowcaseState) -> GuiResult<Shell> {
    let window = ui.create(WidgetKind::Window, Some("native-gui-rs Showcase"))?;
    ui.set_size(window, 1200, 780)?;

    // Menu bar: routing goes through the shared `Routes` table.
    let menu_bar = ui.create_menu()?;
    let file_menu = ui.add_submenu(menu_bar, "File")?;
    let menu_open = ui.add_menu_item_with_shortcut(file_menu, "Open file…", Some("Ctrl+O"))?;
    let menu_quit = ui.add_menu_item_with_shortcut(file_menu, "Quit", Some("Ctrl+Q"))?;
    let view_menu = ui.add_submenu(menu_bar, "View")?;
    let menu_next = ui.add_menu_item_with_shortcut(view_menu, "Next page", Some("Ctrl+N"))?;
    let menu_prev = ui.add_menu_item_with_shortcut(view_menu, "Previous page", Some("Ctrl+B"))?;
    let menu_log = ui.add_menu_item_with_shortcut(view_menu, "Hide event log", Some("Ctrl+L"))?;
    let go_menu = ui.add_submenu(menu_bar, "Go")?;
    let mut menu_go = Vec::new();
    for page in PageId::ALL {
        menu_go.push(ui.add_menu_item(go_menu, page.label())?);
    }
    let help_menu = ui.add_submenu(menu_bar, "Help")?;
    let menu_about = ui.add_menu_item(help_menu, "About Showcase")?;
    ui.attach_menu_to_window(window, menu_bar)?;

    let mut routes = Routes::new();
    routes.on_menu(menu_open, ShellMessage::OpenDialogs);
    routes.on_menu(menu_quit, ShellMessage::Quit);
    routes.on_menu(menu_next, ShellMessage::NextPage);
    routes.on_menu(menu_prev, ShellMessage::PrevPage);
    routes.on_menu(menu_log, ShellMessage::ToggleLog);
    routes.on_menu(menu_about, ShellMessage::About);
    for (index, item) in menu_go.iter().enumerate() {
        routes.on_menu(*item, ShellMessage::SelectPage(PageId::ALL[index]));
    }

    let root = ui.create(WidgetKind::Container, None)?;
    ui.set_container_direction(root, ContainerDirection::Vertical)?;
    ui.attach(window, root)?;

    // Toolbar: navigation, a page dropdown, density radios, a checkable
    // follow-events tool, and a disabled-state demo.
    let tools = ToolIds {
        back: ToolId(1),
        forward: ToolId(2),
        dropdown: ToolId(3),
        comfortable: ToolId(10),
        compact: ToolId(11),
        follow: ToolId(20),
        disabled: ToolId(30),
    };
    let toolbar = ui.create(WidgetKind::Toolbar, Some("Main"))?;
    ui.attach(root, toolbar)?;
    ui.set_position(toolbar, 20, 20)?;
    ui.set_size(toolbar, 1160, 40)?;
    ui.set_toolbar_items(
        toolbar,
        vec![
            ToolbarItem::Tool(ToolSpec::new(tools.back, "Back").with_tooltip("Previous page")),
            ToolbarItem::Tool(ToolSpec::new(tools.forward, "Forward").with_tooltip("Next page")),
            ToolbarItem::Tool(ToolSpec::new(tools.dropdown, "Pages").with_dropdown()),
            ToolbarItem::Separator,
            ToolbarItem::Tool(
                ToolSpec::new(tools.comfortable, "Comfortable").with_radio_group(tools.comfortable),
            ),
            ToolbarItem::Tool(
                ToolSpec::new(tools.compact, "Compact").with_radio_group(tools.comfortable),
            ),
            ToolbarItem::Separator,
            ToolbarItem::Tool(ToolSpec::new(tools.follow, "Follow events").with_checkable()),
            ToolbarItem::Separator,
            ToolbarItem::Tool(
                ToolSpec::new(tools.disabled, "Disabled")
                    .with_enabled(false)
                    .with_tooltip("Disabled-state demo: this tool never activates"),
            ),
        ],
    )?;
    let _ = ui.set_tool_state(toolbar, tools.comfortable, true);
    let _ = ui.set_tool_state(toolbar, tools.follow, true);

    // Navigation rail.
    let nav = ui.create(WidgetKind::DataList, None)?;
    ui.attach(root, nav)?;
    ui.set_position(nav, 20, 72)?;
    ui.set_size(nav, 220, 520)?;
    let nav_rows: Vec<String> = PageId::ALL
        .iter()
        .map(|page| page.label().to_owned())
        .collect();
    ui.set_data_list_items(nav, &nav_rows)?;
    ui.set_selected_index(nav, state.page.index())?;

    // Content pages.
    let content = ui.create(WidgetKind::Container, None)?;
    ui.set_container_direction(content, ContainerDirection::Vertical)?;
    ui.attach(root, content)?;
    ui.set_position(content, 252, 72)?;
    ui.set_size(content, 928, 520)?;
    let pages = pages::build_all(ui, content, state)?;

    // Event log + status bar.
    let log_list = ui.create(WidgetKind::DataList, None)?;
    ui.attach(root, log_list)?;
    ui.set_position(log_list, 20, 604)?;
    ui.set_size(log_list, 1160, 110)?;
    ui.set_data_list_items(log_list, &state.log.rows())?;

    let status = ui.create(WidgetKind::Label, Some(&state.status_line()))?;
    ui.attach(root, status)?;
    ui.set_position(status, 20, 724)?;
    ui.set_size(status, 860, 20)?;
    let status_progress = ui.create(WidgetKind::ProgressBar, Some("Activity"))?;
    ui.attach(root, status_progress)?;
    ui.set_position(status_progress, 900, 722)?;
    ui.set_size(status_progress, 280, 20)?;
    ui.set_value(status_progress, 0)?;

    let shell = Shell {
        ids: ShellIds {
            window,
            toolbar,
            nav,
            content,
            log_list,
            status,
            status_progress,
            menus: MenuIds {
                open: menu_open,
                quit: menu_quit,
                next: menu_next,
                prev: menu_prev,
                log: menu_log,
                about: menu_about,
                go: menu_go,
            },
            tools,
            pages,
        },
        routes,
    };

    state.apply_theme(ui);
    switch_page(ui, &shell, state, state.page)?;
    apply_log_visibility(ui, &shell, state)?;
    refresh_status(ui, &shell, state)?;
    ui.show(window)?;
    Ok(shell)
}

/// Applies one dispatched event; returns [`ShellFlow::Exit`] when the window
/// closed or Quit was chosen.
pub fn handle<B: Backend>(
    ui: &mut Ui<B>,
    shell: &Shell,
    state: &mut ShowcaseState,
    event: UiEvent,
) -> GuiResult<ShellFlow> {
    if let Some(line) = state.log.record(&event) {
        state.last_event = line;
        refresh_log(ui, shell, state)?;
    }

    if let Some(message) = shell.routes.translate(&event) {
        return apply_message(ui, shell, state, message);
    }

    let ids = &shell.ids;
    match event {
        UiEvent::WindowClosed { .. } => return Ok(ShellFlow::Exit),

        // Navigation rail.
        UiEvent::SelectionChanged {
            widget_id, index, ..
        } if widget_id == ids.nav => {
            if let Some(page) = index.and_then(|index| PageId::ALL.get(index).copied()) {
                switch_page(ui, shell, state, page)?;
            }
        }

        // Overview page.
        UiEvent::Clicked { widget_id } if widget_id == ids.pages.overview.controls_button => {
            switch_page(ui, shell, state, PageId::Controls)?;
        }
        UiEvent::Clicked { widget_id } if widget_id == ids.pages.overview.dialogs_button => {
            switch_page(ui, shell, state, PageId::Dialogs)?;
        }
        UiEvent::Clicked { widget_id } if widget_id == ids.pages.overview.ping_button => {
            state
                .log
                .record_line("Ping from the Overview page".to_owned());
            refresh_log(ui, shell, state)?;
        }

        // Controls page.
        UiEvent::Clicked { widget_id } if widget_id == ids.pages.controls.counter_button => {
            state.counter += 1;
            ui.set_text(
                ids.pages.controls.counter_button,
                &format!("Clicked {} times", state.counter),
            )?;
            refresh_controls(ui, ids, state)?;
        }
        UiEvent::Toggled { widget_id, checked } if widget_id == ids.pages.controls.checkbox => {
            state.checked = checked;
            refresh_controls(ui, ids, state)?;
        }
        UiEvent::Toggled { widget_id, checked } if widget_id == ids.pages.controls.radio_a => {
            if checked {
                state.radio_b = false;
            }
            refresh_controls(ui, ids, state)?;
        }
        UiEvent::Toggled { widget_id, checked } if widget_id == ids.pages.controls.radio_b => {
            state.radio_b = checked;
            refresh_controls(ui, ids, state)?;
        }
        UiEvent::SelectionChanged {
            widget_id,
            index: Some(index),
            ..
        } if widget_id == ids.pages.controls.combo => {
            state.combo_index = index.min(2);
            refresh_controls(ui, ids, state)?;
        }
        UiEvent::ValueChanged { widget_id, value }
            if widget_id == ids.pages.controls.slider || widget_id == ids.pages.controls.spin =>
        {
            let value = value.clamp(0, 100);
            state.slider = value;
            state.spin = value;
            let _ = ui.set_value(ids.pages.controls.slider, value);
            let _ = ui.set_value(ids.pages.controls.spin, value);
            let _ = ui.set_value(ids.pages.controls.progress, value);
            refresh_controls(ui, ids, state)?;
        }
        UiEvent::DateChanged {
            widget_id,
            iso_date,
        } if widget_id == ids.pages.controls.date => {
            state.date_iso = iso_date;
            refresh_controls(ui, ids, state)?;
        }

        // Dialogs page.
        UiEvent::SelectionChanged {
            widget_id,
            selected,
            index: _,
        } if widget_id == ids.pages.dialogs.open_chooser => {
            state.last_selection = selected.clone();
            let text = match &selected {
                Some(path) => format!("Selected: {path}"),
                None => "Open cancelled".to_owned(),
            };
            ui.set_text(ids.pages.dialogs.open_label, &text)?;
        }
        UiEvent::SelectionChanged {
            widget_id,
            selected,
            index: _,
        } if widget_id == ids.pages.dialogs.folder_chooser => {
            let text = match &selected {
                Some(path) => format!("Folder: {path}"),
                None => "Folder cancelled".to_owned(),
            };
            ui.set_text(ids.pages.dialogs.folder_label, &text)?;
        }
        UiEvent::SelectionChanged {
            widget_id,
            index: Some(index),
            ..
        } if widget_id == ids.pages.dialogs.alert_level => {
            state.alert_level = index.min(2);
            let _ = ui.set_alert_level(ids.pages.dialogs.alert, state.alert_level());
            refresh_controls(ui, ids, state)?;
        }
        UiEvent::ColorChanged { widget_id, color }
            if Some(widget_id) == ids.pages.dialogs.color_dialog =>
        {
            state.color = color;
            apply_color_label(ui, ids, state)?;
        }
        UiEvent::ColorSelected {
            widget_id,
            color: Some(color),
        } if Some(widget_id) == ids.pages.dialogs.color_dialog => {
            state.color = color;
            apply_color_label(ui, ids, state)?;
        }
        UiEvent::ColorSelected {
            widget_id,
            color: None,
        } if Some(widget_id) == ids.pages.dialogs.color_dialog => {
            state.last_event = "ColorSelected (cancelled)".to_owned();
        }
        UiEvent::FontChanged {
            widget_id,
            descriptor,
        } if Some(widget_id) == ids.pages.dialogs.font_dialog => {
            state.font = descriptor;
            apply_font_label(ui, ids, state)?;
        }
        UiEvent::FontSelected {
            widget_id,
            selection: Some((descriptor, _)),
        } if Some(widget_id) == ids.pages.dialogs.font_dialog => {
            state.font = descriptor;
            apply_font_label(ui, ids, state)?;
        }
        UiEvent::FontSelected {
            widget_id,
            selection: None,
        } if Some(widget_id) == ids.pages.dialogs.font_dialog => {
            state.last_event = "FontSelected (cancelled)".to_owned();
        }

        // Data page.
        UiEvent::TextChanged { widget_id, text } if widget_id == ids.pages.data.filter => {
            state.data_filter = text;
            ui.set_data_list_items(ids.pages.data.entries, &state.data_list_rows())?;
            ui.set_data_list_items(ids.pages.data.list_view, &state.data_list_rows())?;
        }
        UiEvent::SelectionChanged {
            widget_id,
            selected,
            ..
        } if widget_id == ids.pages.data.entries
            || widget_id == ids.pages.data.list_view
            || widget_id == ids.pages.data.tree =>
        {
            state.data_note = match selected {
                Some(label) => format!("selected: {label}"),
                None => "selection cleared".to_owned(),
            };
            ui.set_text(ids.pages.data.note, &state.data_note)?;
        }
        UiEvent::GridSelectionChanged { widget_id, .. } if widget_id == ids.pages.data.grid => {
            state.data_note = "grid selection changed".to_owned();
            ui.set_text(ids.pages.data.note, &state.data_note)?;
        }
        UiEvent::GridCellEditingFinished {
            widget_id,
            new_value,
            ..
        } if widget_id == ids.pages.data.grid => {
            state.grid_edits += 1;
            state.data_note = format!("grid edit #{} -> \"{}\"", state.grid_edits, new_value);
            ui.set_text(ids.pages.data.note, &state.data_note)?;
        }
        UiEvent::Clicked { widget_id } if widget_id == ids.pages.data.copy_button => {
            state.data_note = match ui.copy_to_clipboard(ids.pages.data.entries) {
                Ok(()) => format!(
                    "copied {} rows to the clipboard",
                    state.data_list_rows().len()
                ),
                Err(error) => format!("copy failed: {error}"),
            };
            ui.set_text(ids.pages.data.note, &state.data_note)?;
        }
        UiEvent::Clicked { widget_id } if widget_id == ids.pages.data.paste_button => {
            state.data_note = match ui.paste_from_clipboard(ids.pages.data.entries) {
                Ok(()) => {
                    let rows = ui
                        .widget(ids.pages.data.entries)
                        .map(|spec| spec.data_list_items.len())
                        .unwrap_or(0);
                    format!("pasted; list now has {rows} rows")
                }
                Err(error) => format!("paste failed: {error}"),
            };
            ui.set_text(ids.pages.data.note, &state.data_note)?;
        }

        // Layout page.
        UiEvent::Clicked { widget_id } if widget_id == ids.pages.layout.toggle_button => {
            state.split_horizontal = !state.split_horizontal;
            let direction = if state.split_horizontal {
                ContainerDirection::Horizontal
            } else {
                ContainerDirection::Vertical
            };
            ui.set_container_direction(ids.pages.layout.split, direction)?;
            ui.set_text(
                ids.pages.layout.split_status,
                &format!(
                    "split: {}",
                    if state.split_horizontal {
                        "horizontal"
                    } else {
                        "vertical"
                    }
                ),
            )?;
        }

        // Canvas page.
        UiEvent::Clicked { widget_id } if widget_id == ids.pages.canvas.ink_button => {
            state.pen_color = Rgba::rgb(0x1f, 0x2d, 0x3d);
        }
        UiEvent::Clicked { widget_id } if widget_id == ids.pages.canvas.blue_button => {
            state.pen_color = Rgba::rgb(0x25, 0x63, 0xeb);
        }
        UiEvent::Clicked { widget_id } if widget_id == ids.pages.canvas.red_button => {
            state.pen_color = Rgba::rgb(0xd9, 0x53, 0x4f);
        }
        UiEvent::Clicked { widget_id } if widget_id == ids.pages.canvas.erase_button => {
            state.pen_color = Rgba::rgb(0xff, 0xff, 0xff);
        }
        UiEvent::Clicked { widget_id } if widget_id == ids.pages.canvas.undo_button => {
            state.sketch.undo();
            apply_canvas(ui, ids, state)?;
        }
        UiEvent::Clicked { widget_id } if widget_id == ids.pages.canvas.redo_button => {
            state.sketch.redo();
            apply_canvas(ui, ids, state)?;
        }
        UiEvent::Clicked { widget_id } if widget_id == ids.pages.canvas.clear_button => {
            state.sketch.clear();
            apply_canvas(ui, ids, state)?;
        }
        UiEvent::PointerDown {
            widget_id, x, y, ..
        } if widget_id == ids.pages.canvas.canvas => {
            state.canvas_drawing = true;
            state.canvas_last = Some((x, y));
        }
        UiEvent::PointerMove { widget_id, x, y }
            if widget_id == ids.pages.canvas.canvas && state.canvas_drawing =>
        {
            if let Some((last_x, last_y)) = state.canvas_last {
                state.sketch.stroke(last_x, last_y, x, y, state.pen_color);
            }
            state.canvas_last = Some((x, y));
            apply_canvas(ui, ids, state)?;
        }
        UiEvent::PointerUp {
            widget_id, x, y, ..
        } if widget_id == ids.pages.canvas.canvas && state.canvas_drawing => {
            if let Some((last_x, last_y)) = state.canvas_last {
                state.sketch.stroke(last_x, last_y, x, y, state.pen_color);
            }
            state.canvas_drawing = false;
            state.canvas_last = Some((x, y));
            apply_canvas(ui, ids, state)?;
        }

        // Async page.
        UiEvent::Clicked { widget_id } if widget_id == ids.pages.async_page.start_button => {
            if state.jobs.running.is_none() {
                let proxy = ui.task_proxy();
                let token = proxy.start_task();
                let spec = JobSpec::new("Showcase job", 12, 8);
                let targets = JobTargets {
                    status: ids.pages.async_page.status,
                    progress: ids.pages.async_page.progress,
                };
                let _ = ui.set_text(
                    ids.pages.async_page.status,
                    &background_jobs::status_line(&spec.name, 0, spec.steps),
                );
                let _ = ui.set_enabled(ids.pages.async_page.start_button, false);
                let _ = ui.set_enabled(ids.pages.async_page.cancel_button, true);
                state.jobs.log.push(format!("start {}", spec.name));
                let handle =
                    background_jobs::spawn_job(proxy.clone(), token.clone(), targets, spec.clone());
                state.jobs.running = Some(background_jobs::RunningJob {
                    spec,
                    token,
                    handle,
                });
                state.jobs.active = true;
                refresh_jobs_log(ui, ids, state)?;
            }
        }
        UiEvent::Clicked { widget_id } if widget_id == ids.pages.async_page.cancel_button => {
            if let Some(job) = &state.jobs.running {
                job.request_cancel();
                state
                    .jobs
                    .log
                    .push(format!("cancel requested for {}", job.spec.name));
                refresh_jobs_log(ui, ids, state)?;
            }
        }
        UiEvent::Task(TaskEvent::Finished { task }) => {
            if let Some(job) = state.jobs.running.take() {
                if job.token.id() == task {
                    let cancelled = job.is_cancelled();
                    state
                        .jobs
                        .log
                        .push(background_jobs::final_line(&job.spec.name, cancelled));
                    job.join();
                    state.jobs.active = false;
                    let _ = ui.set_enabled(ids.pages.async_page.start_button, true);
                    let _ = ui.set_enabled(ids.pages.async_page.cancel_button, false);
                    refresh_jobs_log(ui, ids, state)?;
                } else {
                    state.jobs.running = Some(job);
                }
            }
        }
        UiEvent::Task(TaskEvent::Failed { task, message }) => {
            if let Some(job) = state.jobs.running.take() {
                if job.token.id() == task {
                    state
                        .jobs
                        .log
                        .push(format!("failed {}: {message}", job.spec.name));
                    job.join();
                    state.jobs.active = false;
                    let _ = ui.set_enabled(ids.pages.async_page.start_button, true);
                    let _ = ui.set_enabled(ids.pages.async_page.cancel_button, false);
                    refresh_jobs_log(ui, ids, state)?;
                } else {
                    state.jobs.running = Some(job);
                }
            }
        }

        // Input & Focus page.
        UiEvent::FocusChanged { widget_id, focused }
            if widget_id == ids.pages.input.name
                || widget_id == ids.pages.input.email
                || widget_id == ids.pages.input.notes =>
        {
            state.input_focus = format!(
                "focus: field #{} {}",
                widget_id.0,
                if focused { "gained" } else { "lost" }
            );
            ui.set_text(ids.pages.input.focus_label, &state.input_focus)?;
        }
        UiEvent::KeyDown { widget_id, .. }
            if widget_id == ids.pages.input.name
                || widget_id == ids.pages.input.email
                || widget_id == ids.pages.input.notes =>
        {
            state.input_key = "key: down".to_owned();
            ui.set_text(ids.pages.input.key_label, &state.input_key)?;
        }
        UiEvent::Char { widget_id, .. }
            if widget_id == ids.pages.input.name
                || widget_id == ids.pages.input.email
                || widget_id == ids.pages.input.notes =>
        {
            state.input_key = "key: char".to_owned();
            ui.set_text(ids.pages.input.key_label, &state.input_key)?;
        }
        UiEvent::KeyUp { widget_id, .. }
            if widget_id == ids.pages.input.name
                || widget_id == ids.pages.input.email
                || widget_id == ids.pages.input.notes =>
        {
            state.input_key = "key: up".to_owned();
            ui.set_text(ids.pages.input.key_label, &state.input_key)?;
        }
        UiEvent::CompositionChanged { widget_id, text }
            if widget_id == ids.pages.input.name
                || widget_id == ids.pages.input.email
                || widget_id == ids.pages.input.notes =>
        {
            state.input_preedit = match text {
                Some(preedit) if !preedit.is_empty() => format!("preedit: {preedit}"),
                _ => "preedit: (cleared)".to_owned(),
            };
            ui.set_text(ids.pages.input.preedit_label, &state.input_preedit)?;
        }

        // Look & Feel page.
        UiEvent::Clicked { widget_id } if widget_id == ids.pages.look.light_button => {
            state.theme = ThemeChoice::Light;
            state.apply_theme(ui);
            state.look_note = state.theme_note.clone();
            ui.set_text(ids.pages.look.note, &state.look_note)?;
        }
        UiEvent::Clicked { widget_id } if widget_id == ids.pages.look.dark_button => {
            state.theme = ThemeChoice::Dark;
            state.apply_theme(ui);
            state.look_note = state.theme_note.clone();
            ui.set_text(ids.pages.look.note, &state.look_note)?;
        }
        UiEvent::Clicked { widget_id } if widget_id == ids.pages.look.slate_button => {
            ui.set_background_color(ids.pages.look.swatch, Color::rgb(0x64, 0x74, 0x8b))?;
            state.look_note = "swatch: slate".to_owned();
            ui.set_text(ids.pages.look.note, &state.look_note)?;
        }
        UiEvent::Clicked { widget_id } if widget_id == ids.pages.look.amber_button => {
            ui.set_background_color(ids.pages.look.swatch, Color::rgb(0xd9, 0x8a, 0x04))?;
            state.look_note = "swatch: amber".to_owned();
            ui.set_text(ids.pages.look.note, &state.look_note)?;
        }
        UiEvent::Clicked { widget_id } if widget_id == ids.pages.look.rose_button => {
            ui.set_background_color(ids.pages.look.swatch, Color::rgb(0xe1, 0x1d, 0x48))?;
            state.look_note = "swatch: rose".to_owned();
            ui.set_text(ids.pages.look.note, &state.look_note)?;
        }

        // A11y & i18n page.
        UiEvent::SelectionChanged {
            widget_id,
            index: Some(index),
            ..
        } if widget_id == ids.pages.a11y.locales => {
            state.locale_index = index.min(super::i18n::LOCALES.len().saturating_sub(1));
            let texts = super::i18n::samples(state.locale_index);
            for (slot, (key, text)) in texts.iter().enumerate() {
                ui.set_text(ids.pages.a11y.samples[slot], &format!("{key}: {text}"))?;
            }
        }

        // Declarative page.
        UiEvent::Clicked { widget_id } if widget_id == ids.pages.declarative.minus_button => {
            state.signal.update(|value| *value -= 1);
            refresh_signal(ui, ids, state)?;
        }
        UiEvent::Clicked { widget_id } if widget_id == ids.pages.declarative.plus_button => {
            state.signal.update(|value| *value += 1);
            refresh_signal(ui, ids, state)?;
        }
        UiEvent::Clicked { widget_id } if widget_id == ids.pages.declarative.reset_button => {
            state.signal.set(0);
            refresh_signal(ui, ids, state)?;
        }

        // GPU page.
        UiEvent::Clicked { widget_id } if widget_id == ids.pages.gpu.draw_button => {
            state.gpu_note = match ui.draw_demo_cube(ids.pages.gpu.canvas) {
                Ok(()) => "draw_demo_cube: accepted by this lane".to_owned(),
                Err(error) => format!("draw_demo_cube: not supported here ({error})"),
            };
            ui.set_text(ids.pages.gpu.status, &state.gpu_note)?;
        }

        // Toolbar.
        UiEvent::ToolActivated { tool_id, .. } if tool_id == ids.tools.back => {
            switch_page(ui, shell, state, state.page.prev())?;
        }
        UiEvent::ToolActivated { tool_id, .. } if tool_id == ids.tools.forward => {
            switch_page(ui, shell, state, state.page.next())?;
        }
        UiEvent::ToolActivated { tool_id, .. } if tool_id == ids.tools.dropdown => {
            state.last_event = "ToolDropdown: the app composes the page menu".to_owned();
        }
        UiEvent::ToolToggled {
            tool_id, checked, ..
        } if tool_id == ids.tools.compact => {
            state.density_compact = checked;
        }
        UiEvent::ToolToggled {
            tool_id, checked, ..
        } if tool_id == ids.tools.comfortable => {
            state.density_compact = !checked;
        }
        UiEvent::ToolToggled {
            tool_id, checked, ..
        } if tool_id == ids.tools.follow => {
            state.log.set_paused(!checked);
        }

        _ => {}
    }

    refresh_status(ui, shell, state)?;
    Ok(ShellFlow::Continue)
}

fn apply_message<B: Backend>(
    ui: &mut Ui<B>,
    shell: &Shell,
    state: &mut ShowcaseState,
    message: ShellMessage,
) -> GuiResult<ShellFlow> {
    match message {
        ShellMessage::SelectPage(page) => switch_page(ui, shell, state, page)?,
        ShellMessage::NextPage => switch_page(ui, shell, state, state.page.next())?,
        ShellMessage::PrevPage => switch_page(ui, shell, state, state.page.prev())?,
        ShellMessage::ToggleLog => {
            state.log_visible = !state.log_visible;
            apply_log_visibility(ui, shell, state)?;
        }
        ShellMessage::Quit => return Ok(ShellFlow::Exit),
        ShellMessage::About => {
            let _ = ui.set_alert_level(shell.ids.pages.dialogs.alert, state.alert_level());
            let _ = ui.activate(shell.ids.pages.dialogs.alert);
            state.last_event = "About Showcase (alert dialog activated)".to_owned();
        }
        ShellMessage::OpenDialogs => {
            switch_page(ui, shell, state, PageId::Dialogs)?;
            let _ = ui.activate(shell.ids.pages.dialogs.open_chooser);
        }
    }
    refresh_status(ui, shell, state)?;
    Ok(ShellFlow::Continue)
}

/// Switches the visible page and refreshes the chrome around it.
pub fn switch_page<B: Backend>(
    ui: &mut Ui<B>,
    shell: &Shell,
    state: &mut ShowcaseState,
    page: PageId,
) -> GuiResult<()> {
    state.page = page;
    for candidate in PageId::ALL {
        let container = shell.ids.pages.container(candidate);
        if candidate == page {
            ui.show(container)?;
        } else {
            ui.hide(container)?;
        }
    }
    ui.set_selected_index(shell.ids.nav, page.index())?;

    let first = page.index() == 0;
    let last = page.index() + 1 == PageId::ALL.len();
    let _ = ui.update_tool(
        shell.ids.toolbar,
        shell.ids.tools.back,
        ToolUpdate::new().with_enabled(!first),
    );
    let _ = ui.update_tool(
        shell.ids.toolbar,
        shell.ids.tools.forward,
        ToolUpdate::new().with_enabled(!last),
    );
    // B-466 relabel path: the next/previous items say where they lead.
    let _ = ui.set_menu_item_text(
        shell.ids.menus.next,
        &format!("Next page (→ {})", page.next().label()),
    );
    let _ = ui.set_menu_item_text(
        shell.ids.menus.prev,
        &format!("Previous page (→ {})", page.prev().label()),
    );
    refresh_status(ui, shell, state)?;
    Ok(())
}

fn apply_log_visibility<B: Backend>(
    ui: &mut Ui<B>,
    shell: &Shell,
    state: &mut ShowcaseState,
) -> GuiResult<()> {
    if state.log_visible {
        ui.show(shell.ids.log_list)?;
    } else {
        ui.hide(shell.ids.log_list)?;
    }
    let label = if state.log_visible {
        "Hide event log"
    } else {
        "Show event log"
    };
    let _ = ui.set_menu_item_text(shell.ids.menus.log, label);
    Ok(())
}

fn refresh_log<B: Backend>(ui: &mut Ui<B>, shell: &Shell, state: &ShowcaseState) -> GuiResult<()> {
    ui.set_data_list_items(shell.ids.log_list, &state.log.rows())?;
    ui.set_text(
        shell.ids.pages.controls.last_event,
        &format!("last event: {}", state.last_event),
    )?;
    Ok(())
}

fn refresh_controls<B: Backend>(
    ui: &mut Ui<B>,
    ids: &ShellIds,
    state: &ShowcaseState,
) -> GuiResult<()> {
    ui.set_text(ids.pages.controls.summary, &state.controls_summary())?;
    ui.set_text(ids.pages.controls.values, &state.value_summary())?;
    ui.set_text(
        ids.pages.controls.last_event,
        &format!("last event: {}", state.last_event),
    )?;
    Ok(())
}

fn apply_canvas<B: Backend>(
    ui: &mut Ui<B>,
    ids: &ShellIds,
    state: &ShowcaseState,
) -> GuiResult<()> {
    ui.set_canvas_surface(ids.pages.canvas.canvas, &state.sketch.surface())?;
    ui.set_text(ids.pages.canvas.status, &state.canvas_summary())?;
    Ok(())
}

fn refresh_signal<B: Backend>(
    ui: &mut Ui<B>,
    ids: &ShellIds,
    state: &ShowcaseState,
) -> GuiResult<()> {
    ui.set_text(
        ids.pages.declarative.value_label,
        &format!("signal value: {}", state.signal.get()),
    )?;
    Ok(())
}

fn refresh_jobs_log<B: Backend>(
    ui: &mut Ui<B>,
    ids: &ShellIds,
    state: &ShowcaseState,
) -> GuiResult<()> {
    ui.set_data_list_items(ids.pages.async_page.log_list, &state.jobs.log)?;
    Ok(())
}

fn apply_color_label<B: Backend>(
    ui: &mut Ui<B>,
    ids: &ShellIds,
    state: &ShowcaseState,
) -> GuiResult<()> {
    ui.set_text(ids.pages.dialogs.color_label, &state.dialogs_color_text())?;
    ui.set_background_color(
        ids.pages.dialogs.color_label,
        Color::rgb(state.color.r, state.color.g, state.color.b),
    )?;
    Ok(())
}

fn apply_font_label<B: Backend>(
    ui: &mut Ui<B>,
    ids: &ShellIds,
    state: &ShowcaseState,
) -> GuiResult<()> {
    ui.set_text(ids.pages.dialogs.font_label, &state.dialogs_font_text())?;
    Ok(())
}

fn refresh_status<B: Backend>(
    ui: &mut Ui<B>,
    shell: &Shell,
    state: &ShowcaseState,
) -> GuiResult<()> {
    ui.set_text(shell.ids.status, &state.status_line())?;
    let activity = (state.log.total() % 101) as i32;
    ui.set_value(shell.ids.status_progress, activity)?;
    Ok(())
}
