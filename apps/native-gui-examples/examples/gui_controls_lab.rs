//! Native controls lab: a searchable, categorized browser of the portable
//! widget set with a live preview, inspector controls, and an event log.
//!
//! `NATIVE_GUI_SHOWCASE_LIST=1` prints the documented actions;
//! `NATIVE_GUI_SHOWCASE_STEP=<id>` starts in that action's result state (B-1676).
//!
//! The shared model lives in `examples/common/controls_lab.rs`; the headless
//! counterpart is `examples/mock_controls_lab.rs`.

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

#[path = "common/controls_lab.rs"]
mod controls_lab;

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

use controls_lab::{Category, LabState, CATALOG};
use native_gui::app::{App, AppFlow};
use native_gui::{
    Backend, ContainerDirection, GuiResult, IconRole, LabelWrap, MenuItemId, Ui, UiEvent, WidgetId,
    WidgetKind,
};

/// Menu item ids created by [`build_menu`].
#[derive(Clone)]
struct MenuIds {
    file_reset: MenuItemId,
    file_clear_log: MenuItemId,
    file_exit: MenuItemId,
    category_all: MenuItemId,
    category_items: Vec<(MenuItemId, Category)>,
    help_about: MenuItemId,
}

/// Widget ids created by [`build_widgets`].
#[derive(Clone)]
struct Ids {
    window: WidgetId,
    search: WidgetId,
    categories: WidgetId,
    entries: WidgetId,
    preview_container: WidgetId,
    text_label: WidgetId,
    text_input: WidgetId,
    value_slider: WidgetId,
    enabled_toggle: WidgetId,
    hidden_toggle: WidgetId,
    reset_button: WidgetId,
    status: WidgetId,
    log_label: WidgetId,
    menus: MenuIds,
}

/// Builds the menu bar attached to the main window.
fn build_menu<B: Backend>(ui: &mut Ui<B>, window: WidgetId) -> GuiResult<MenuIds> {
    let menu_bar = ui.create_menu()?;

    // File menu: Reset Preview, Clear Event Log, Exit
    let file = ui.add_submenu(menu_bar, "File")?;
    let file_reset = ui.add_menu_item_with_shortcut(file, "Reset Preview", Some("Ctrl+R"))?;
    let file_clear_log = ui.add_menu_item_with_shortcut(file, "Clear Event Log", Some("Ctrl+L"))?;
    let file_exit = ui.add_menu_item_with_shortcut(file, "Exit", Some("Ctrl+Q"))?;

    // Categories menu: All Categories, followed by each individual category
    let cat_menu = ui.add_submenu(menu_bar, "Categories")?;
    let category_all = ui.add_menu_item(cat_menu, "All Categories")?;
    let mut category_items = Vec::new();
    for category in Category::ALL {
        let item = ui.add_menu_item(cat_menu, category.label())?;
        category_items.push((item, category));
    }

    // Help menu: About Controls Lab
    let help = ui.add_submenu(menu_bar, "Help")?;
    let help_about = ui.add_menu_item(help, "About Controls Lab")?;

    ui.attach_menu_to_window(window, menu_bar)?;

    Ok(MenuIds {
        file_reset,
        file_clear_log,
        file_exit,
        category_all,
        category_items,
        help_about,
    })
}

/// App state driven by [`app::run`].
pub struct ControlsLabApp {
    ids: Option<Ids>,
    lab: LabState,
    preview: Option<WidgetId>,
    settled: bool,
    last_layout_size: Option<(i32, i32)>,
}

impl Default for ControlsLabApp {
    fn default() -> Self {
        Self::new()
    }
}

impl ControlsLabApp {
    pub fn new() -> Self {
        Self {
            ids: None,
            lab: LabState::new(),
            preview: None,
            settled: false,
            last_layout_size: None,
        }
    }

    fn reset_preview<B: Backend>(&mut self, ui: &mut Ui<B>, ids: &Ids) {
        self.lab.reset();
        let _ = ui.set_text(ids.text_input, self.lab.text());
        let _ = ui.set_value(ids.value_slider, self.lab.value());
        let _ = ui.set_checked(ids.enabled_toggle, self.lab.enabled());
        let _ = ui.set_checked(ids.hidden_toggle, !self.lab.visible());
        rebuild_preview(ui, ids.preview_container, &mut self.preview, &self.lab);
    }
}

/// Builds the widget tree; returns the ids the event loop works with.
fn build_widgets<B: Backend>(ui: &mut Ui<B>, lab: &LabState) -> GuiResult<Ids> {
    let window = ui
        .create(WidgetKind::Window, Some("Controls Lab"))
        .expect("window should be created");
    ui.set_size(window, 960, 680).expect("size window");
    ui.set_min_size(window, 800, 560).expect("min size window");

    // Filter row.
    let search = ui
        .create(WidgetKind::TextInput, Some(""))
        .expect("search input should be created");
    ui.attach(window, search).expect("attach search");
    ui.set_position(search, 20, 20).expect("position search");
    ui.set_size(search, 680, 28).expect("size search");
    ui.set_min_size(search, 300, 28).expect("min size search");
    ui.set_tooltip(
        search,
        "Type to filter the catalog (name, category, or description)",
    )
    .expect("tooltip search");

    // Category list: "All" + every category (all items fit without clipping at 210px).
    let categories = ui
        .create(WidgetKind::DataList, None)
        .expect("category list should be created");
    ui.set_accessible_name(categories, "Categories")
        .expect("name categories");
    ui.attach(window, categories).expect("attach categories");
    let mut category_rows = vec!["All".to_owned()];
    category_rows.extend(
        Category::ALL
            .iter()
            .map(|category| category.label().to_owned()),
    );
    ui.set_data_list_items(categories, &category_rows)
        .expect("category rows should be set");
    ui.set_position(categories, 20, 60)
        .expect("position categories");
    ui.set_size(categories, 210, 210).expect("size categories");
    ui.set_min_size(categories, 180, 180)
        .expect("min size categories");

    // Entry list.
    let entries = ui
        .create(WidgetKind::DataList, None)
        .expect("entry list should be created");
    ui.set_accessible_name(entries, "Controls")
        .expect("name entries");
    ui.attach(window, entries).expect("attach entries");
    ui.set_position(entries, 250, 60).expect("position entries");
    ui.set_size(entries, 450, 210).expect("size entries");
    ui.set_min_size(entries, 240, 180)
        .expect("min size entries");
    refresh_entries(ui, entries, lab);

    // Preview area: titled GroupBox provides an explicit container border.
    let preview_container = ui
        .create(WidgetKind::GroupBox, Some("Preview"))
        .expect("preview container should be created");
    ui.attach(window, preview_container)
        .expect("attach preview container");
    ui.set_position(preview_container, 20, 285)
        .expect("position preview container");
    ui.set_size(preview_container, 680, 225)
        .expect("size preview container");
    ui.set_min_size(preview_container, 320, 150)
        .expect("min size preview container");

    // Inspector controls.
    let text_label = ui
        .create(WidgetKind::Label, Some("Preview text:"))
        .expect("text label should be created");
    ui.attach(window, text_label).expect("attach text label");
    ui.set_position(text_label, 720, 35)
        .expect("position text label");
    ui.set_size(text_label, 220, 20).expect("size text label");
    ui.set_min_size(text_label, 220, 20)
        .expect("min size text label");

    let text_input = ui
        .create(WidgetKind::TextInput, Some(lab.text()))
        .expect("text input should be created");
    ui.attach(window, text_input).expect("attach text input");
    ui.set_position(text_input, 720, 60)
        .expect("position text input");
    ui.set_size(text_input, 220, 28).expect("size text input");
    ui.set_min_size(text_input, 220, 28)
        .expect("min size text input");
    ui.set_tooltip(text_input, "Preview text (Ui::set_text)")
        .expect("tooltip text input");

    let value_slider = ui
        .create(WidgetKind::Slider, None)
        .expect("value slider should be created");
    ui.attach(window, value_slider)
        .expect("attach value slider");
    ui.set_position(value_slider, 720, 100)
        .expect("position value slider");
    ui.set_size(value_slider, 220, 24)
        .expect("size value slider");
    ui.set_min_size(value_slider, 220, 24)
        .expect("min size value slider");
    ui.set_range(value_slider, 0, 100)
        .expect("range value slider");
    ui.set_value(value_slider, lab.value())
        .expect("set slider value");
    ui.set_tooltip(value_slider, "Preview value (Ui::set_value)")
        .expect("tooltip value slider");

    let enabled_toggle = ui
        .create(WidgetKind::Checkbox, Some("Enabled"))
        .expect("enabled toggle should be created");
    ui.attach(window, enabled_toggle)
        .expect("attach enabled toggle");
    ui.set_position(enabled_toggle, 720, 140)
        .expect("position enabled toggle");
    ui.set_size(enabled_toggle, 220, 24)
        .expect("size enabled toggle");
    ui.set_min_size(enabled_toggle, 220, 24)
        .expect("min size enabled toggle");
    ui.set_checked(enabled_toggle, lab.enabled())
        .expect("set enabled toggle");

    let hidden_toggle = ui
        .create(WidgetKind::Checkbox, Some("Hidden"))
        .expect("hidden toggle should be created");
    ui.attach(window, hidden_toggle)
        .expect("attach hidden toggle");
    ui.set_position(hidden_toggle, 720, 170)
        .expect("position hidden toggle");
    ui.set_size(hidden_toggle, 220, 24)
        .expect("size hidden toggle");
    ui.set_min_size(hidden_toggle, 220, 24)
        .expect("min size hidden toggle");
    ui.set_checked(hidden_toggle, !lab.visible())
        .expect("set hidden toggle");

    let reset_button = ui
        .create(WidgetKind::Button, Some("Reset preview"))
        .expect("reset button should be created");
    ui.attach(window, reset_button)
        .expect("attach reset button");
    ui.set_position(reset_button, 720, 210)
        .expect("position reset button");
    ui.set_size(reset_button, 220, 32)
        .expect("size reset button");
    ui.set_min_size(reset_button, 220, 32)
        .expect("min size reset button");
    ui.set_tooltip(reset_button, "Restore default preview values")
        .expect("tooltip reset button");
    ui.set_icon(reset_button, Some(IconRole::Refresh))
        .expect("reset icon");

    // Status + event log.
    let status = ui
        .create(WidgetKind::Label, Some(&lab.status_line()))
        .expect("status label should be created");
    ui.attach(window, status).expect("attach status");
    ui.set_position(status, 20, 535).expect("position status");
    ui.set_size(status, 920, 22).expect("size status");
    ui.set_min_size(status, 200, 22).expect("min size status");
    let _ = ui.set_label_wrap(status, LabelWrap::Word);

    let log_label = ui
        .create(WidgetKind::DataList, None)
        .expect("log label should be created");
    ui.set_accessible_name(log_label, "Event log")
        .expect("name log_label");
    ui.attach(window, log_label).expect("attach log label");
    ui.set_data_list_items(log_label, &["Events: (none yet)".to_owned()])
        .expect("seed log label");
    ui.set_position(log_label, 20, 561)
        .expect("position log label");
    ui.set_size(log_label, 920, 103).expect("size log label");
    ui.set_min_size(log_label, 200, 60)
        .expect("min size log label");

    let menus = build_menu(ui, window)?;

    Ok(Ids {
        window,
        search,
        categories,
        entries,
        preview_container,
        text_label,
        text_input,
        value_slider,
        enabled_toggle,
        hidden_toggle,
        reset_button,
        status,
        log_label,
        menus,
    })
}

fn relayout<B: Backend>(ui: &mut Ui<B>, ids: &Ids, width: i32, height: i32) {
    let content_width = (width - 40).max(420);
    let left_width = 210;
    let inspector_width = 220;
    let center_width = (content_width - left_width - inspector_width - 40).max(200);
    let list_height = ((height - 350) / 2).max(180);
    let preview_y = 60 + list_height + 15;
    let preview_height = (height - preview_y - 170).max(140);
    let log_y = preview_y + preview_height + 25;
    let inspector_x = 20 + content_width - inspector_width;

    let search_width = (content_width - inspector_width - 20).max(300);
    let _ = ui.set_position(ids.search, 20, 20);
    let _ = ui.set_size(ids.search, search_width, 28);

    let _ = ui.set_position(ids.categories, 20, 60);
    let _ = ui.set_size(ids.categories, left_width, list_height);

    let _ = ui.set_position(ids.entries, 20 + left_width + 20, 60);
    let _ = ui.set_size(ids.entries, center_width, list_height);

    let _ = ui.set_position(ids.preview_container, 20, preview_y);
    let _ = ui.set_size(
        ids.preview_container,
        content_width - inspector_width - 20,
        preview_height,
    );

    let _ = ui.set_position(ids.text_label, inspector_x, 35);
    let _ = ui.set_size(ids.text_label, inspector_width, 20);
    let _ = ui.set_position(ids.text_input, inspector_x, 60);
    let _ = ui.set_size(ids.text_input, inspector_width, 28);
    let _ = ui.set_position(ids.value_slider, inspector_x, 100);
    let _ = ui.set_size(ids.value_slider, inspector_width, 24);
    let _ = ui.set_position(ids.enabled_toggle, inspector_x, 140);
    let _ = ui.set_size(ids.enabled_toggle, inspector_width, 24);
    let _ = ui.set_position(ids.hidden_toggle, inspector_x, 170);
    let _ = ui.set_size(ids.hidden_toggle, inspector_width, 24);
    let _ = ui.set_position(ids.reset_button, inspector_x, 210);
    let _ = ui.set_size(ids.reset_button, inspector_width, 32);

    let _ = ui.set_position(ids.status, 20, log_y);
    let _ = ui.set_size(ids.status, content_width, 22);
    let _ = ui.set_position(ids.log_label, 20, log_y + 26);
    let _ = ui.set_size(ids.log_label, content_width, (height - log_y - 42).max(60));
}

impl<B: Backend> App<B> for ControlsLabApp {
    fn build(&mut self, ui: &mut Ui<B>) -> GuiResult<WidgetId> {
        let ids = build_widgets(ui, &self.lab)?;
        self.lab.select_kind(WidgetKind::Button);
        if let Some(entry) = self.lab.selected_entry() {
            if let Some(pos) = self
                .lab
                .visible_entries()
                .iter()
                .position(|&idx| CATALOG[idx].kind == entry.kind)
            {
                let _ = ui.set_selected_index(ids.entries, pos);
            }
        }
        rebuild_preview(ui, ids.preview_container, &mut self.preview, &self.lab);
        let _ = ui.set_text(ids.status, &self.lab.status_line());
        self.last_layout_size = Some((960, 680));
        relayout(ui, &ids, 960, 680);
        // set_selected_index scrolls the entry list so Button is visible,
        // which hid Window/Container/Separator and could clip the first
        // remaining row (X19). Start both lists at row 0; the Button
        // selection and preview stay in place.
        let _ = ui.scroll_to_row(ids.entries, 0);
        let _ = ui.scroll_to_row(ids.categories, 0);
        let window = ids.window;
        self.ids = Some(ids);
        Ok(window)
    }

    /// One event-loop step; `app::run` hands over `&mut Ui`, so lists and
    /// previews refresh inline.
    fn update(&mut self, ui: &mut Ui<B>, event: UiEvent) -> GuiResult<AppFlow> {
        if matches!(event, UiEvent::WindowClosed { .. }) {
            return Ok(AppFlow::Exit);
        }
        let ids = self.ids.clone().expect("build() runs first");

        match event {
            UiEvent::MenuItemSelected { item_id, .. } => {
                if item_id == ids.menus.file_reset {
                    self.reset_preview(ui, &ids);
                    log_event(ui, ids.log_label, &mut self.lab, &event);
                } else if item_id == ids.menus.file_clear_log {
                    self.lab.clear_log();
                    let _ =
                        ui.set_data_list_items(ids.log_label, &["Events: (none yet)".to_owned()]);
                    log_event(ui, ids.log_label, &mut self.lab, &event);
                } else if item_id == ids.menus.file_exit {
                    return Ok(AppFlow::Exit);
                } else if item_id == ids.menus.category_all {
                    self.lab.set_category(None);
                    let _ = ui.set_selected_index(ids.categories, 0);
                    refresh_entries(ui, ids.entries, &self.lab);
                    log_event(ui, ids.log_label, &mut self.lab, &event);
                } else if let Some((_, cat)) = ids
                    .menus
                    .category_items
                    .iter()
                    .find(|(id, _)| *id == item_id)
                    .copied()
                {
                    self.lab.set_category(Some(cat));
                    if let Some(pos) = Category::ALL.iter().position(|c| *c == cat) {
                        let _ = ui.set_selected_index(ids.categories, pos + 1);
                    }
                    refresh_entries(ui, ids.entries, &self.lab);
                    log_event(ui, ids.log_label, &mut self.lab, &event);
                } else if item_id == ids.menus.help_about {
                    let about_text = "Controls Lab — native GUI widget catalog and live inspector";
                    let _ = ui.set_text(ids.status, about_text);
                    log_event(ui, ids.log_label, &mut self.lab, &event);
                }
            }
            UiEvent::SelectionChanged {
                widget_id,
                index: Some(index),
                ..
            } if widget_id == ids.categories => {
                let category = if index == 0 {
                    None
                } else {
                    Category::ALL.get(index - 1).copied()
                };
                self.lab.set_category(category);
                refresh_entries(ui, ids.entries, &self.lab);
                log_event(ui, ids.log_label, &mut self.lab, &event);
            }
            UiEvent::SelectionChanged {
                widget_id,
                index: Some(index),
                ..
            } if widget_id == ids.entries => {
                self.lab.select_row(index);
                rebuild_preview(ui, ids.preview_container, &mut self.preview, &self.lab);
                ui.set_text(ids.status, &self.lab.status_line())
                    .expect("status update should succeed");
                log_event(ui, ids.log_label, &mut self.lab, &event);
            }
            UiEvent::TextChanged {
                widget_id,
                ref text,
            } if widget_id == ids.search => {
                self.lab.set_query(text);
                refresh_entries(ui, ids.entries, &self.lab);
                log_event(ui, ids.log_label, &mut self.lab, &event);
            }
            UiEvent::TextChanged {
                widget_id,
                ref text,
            } if widget_id == ids.text_input => {
                self.lab.set_text(text);
                if let Some(preview) = self.preview {
                    let _ = ui.set_text(preview, text);
                }
                log_event(ui, ids.log_label, &mut self.lab, &event);
            }
            UiEvent::ValueChanged { widget_id, value } if widget_id == ids.value_slider => {
                self.lab.set_value(value);
                if let Some(preview) = self.preview {
                    let _ = ui.set_value(preview, value);
                }
                log_event(ui, ids.log_label, &mut self.lab, &event);
            }
            UiEvent::Toggled { widget_id, checked } if widget_id == ids.enabled_toggle => {
                self.lab.set_enabled(checked);
                ui.set_checked(ids.enabled_toggle, checked)
                    .expect("toggle update should succeed");
                if let Some(preview) = self.preview {
                    let _ = ui.set_enabled(preview, checked);
                }
                log_event(ui, ids.log_label, &mut self.lab, &event);
            }
            UiEvent::Toggled { widget_id, checked } if widget_id == ids.hidden_toggle => {
                self.lab.set_visible(!checked);
                if let Some(preview) = self.preview {
                    if checked {
                        let _ = ui.hide(preview);
                    } else {
                        let _ = ui.show(preview);
                    }
                }
                log_event(ui, ids.log_label, &mut self.lab, &event);
            }
            UiEvent::Clicked { widget_id } if widget_id == ids.reset_button => {
                self.reset_preview(ui, &ids);
                log_event(ui, ids.log_label, &mut self.lab, &event);
            }
            UiEvent::WindowResized { width, height, .. } if width <= 0 || height <= 0 => {
                // Suppress anomalous 0x0 resize startup events during window initialization.
            }
            UiEvent::WindowResized { width, height, .. } => {
                if self.last_layout_size == Some((width, height)) {
                    return Ok(AppFlow::Continue);
                }
                self.last_layout_size = Some((width, height));
                relayout(ui, &ids, width, height);
                if self.settled {
                    log_event(ui, ids.log_label, &mut self.lab, &event);
                } else {
                    self.settled = true;
                }
            }
            other => {
                self.settled = true;
                log_event(ui, ids.log_label, &mut self.lab, &other);
            }
        }

        Ok(AppFlow::Continue)
    }
}

/// Rebuilds the entry rows from the lab's current filter.
fn refresh_entries<B: Backend>(ui: &mut Ui<B>, entries: WidgetId, lab: &LabState) {
    let rows = lab.visible_rows();
    if let Err(err) = ui.set_data_list_items(entries, &rows) {
        eprintln!("entry refresh failed: {err}");
    }
}

/// Recreates the preview widget for the selected catalog entry.
fn rebuild_preview<B: Backend>(
    ui: &mut Ui<B>,
    preview_container: WidgetId,
    preview: &mut Option<WidgetId>,
    lab: &LabState,
) {
    if let Some(current) = preview.take() {
        let _ = ui.remove(current);
    }

    let Some(entry) = lab.selected_entry() else {
        return;
    };

    // B-1489: Radio buttons require multiple options in a group to demonstrate
    // mutual exclusion and group selection semantics.
    let (widget, w, h) = if entry.kind == WidgetKind::RadioButton {
        let group = match ui.create(WidgetKind::Container, None) {
            Ok(c) => c,
            Err(err) => {
                eprintln!("Container is not creatable on this backend: {err}");
                return;
            }
        };
        let _ = ui.set_container_direction(group, ContainerDirection::Horizontal);
        let _ = ui.set_container_gap(group, 16);
        let opt1 = format!("{} (A)", lab.text());
        let opt2 = format!("{} (B)", lab.text());
        let rb1 = match ui.create(WidgetKind::RadioButton, Some(&opt1)) {
            Ok(r) => r,
            Err(err) => {
                eprintln!("RadioButton is not creatable on this backend: {err}");
                return;
            }
        };
        let rb2 = match ui.create(WidgetKind::RadioButton, Some(&opt2)) {
            Ok(r) => r,
            Err(err) => {
                eprintln!("RadioButton is not creatable on this backend: {err}");
                return;
            }
        };
        let _ = ui.attach(group, rb1);
        let _ = ui.attach(group, rb2);
        let _ = ui.set_checked(rb1, lab.checked());
        let _ = ui.set_checked(rb2, !lab.checked());
        let _ = ui.set_enabled(rb1, lab.enabled());
        let _ = ui.set_enabled(rb2, lab.enabled());
        (group, 320, 26)
    } else {
        let created = ui.create(entry.kind, Some(lab.text()));
        let widget = match created {
            Ok(widget) => widget,
            Err(err) => {
                eprintln!("{} is not creatable on this backend: {err}", entry.name);
                return;
            }
        };
        let (w, h) = match entry.kind {
            WidgetKind::Button => (160, 34),
            WidgetKind::Checkbox => (200, 26),
            WidgetKind::TextInput => (240, 28),
            WidgetKind::Slider | WidgetKind::ProgressBar => (240, 24),
            WidgetKind::Label => (260, 26),
            WidgetKind::SpinBox => (120, 28),
            _ => (280, 120),
        };
        let _ = ui.set_value(widget, lab.value());
        let _ = ui.set_checked(widget, lab.checked());
        let _ = ui.set_enabled(widget, lab.enabled());
        (widget, w, h)
    };

    ui.attach(preview_container, widget)
        .expect("preview should attach");
    ui.set_position(widget, 20, 32).expect("position preview");
    ui.set_size(widget, w, h).expect("size preview");
    ui.set_min_size(widget, w, h).expect("min size preview");
    if !lab.visible() {
        let _ = ui.hide(widget);
    }
    *preview = Some(widget);
}

/// Appends an event to the lab log and refreshes the log label.
fn log_event<B: Backend>(ui: &mut Ui<B>, log_label: WidgetId, lab: &mut LabState, event: &UiEvent) {
    if !lab.record_event(event) {
        return;
    }
    let summary = if lab.log().is_empty() {
        "Events: (none yet)".to_owned()
    } else {
        let raw = format!("Events: {}", lab.log().join("  |  "));
        if raw.chars().count() > 100 {
            let truncated: String = raw.chars().take(99).collect();
            format!("{truncated}…")
        } else {
            raw
        }
    };
    if let Err(err) = ui.set_data_list_items(log_label, &[summary]) {
        #[cfg(any(
            all(target_os = "linux", feature = "gtk-backend"),
            all(target_os = "windows", feature = "windows-backend"),
            all(target_os = "macos", feature = "cocoa-backend"),
            all(target_arch = "wasm32", feature = "web-backend"),
            all(not(target_arch = "wasm32"), feature = "tui-backend"),
        ))]
        platform_backend::report_degraded(format!("log update failed: {err}"));
        #[cfg(not(any(
            all(target_os = "linux", feature = "gtk-backend"),
            all(target_os = "windows", feature = "windows-backend"),
            all(target_os = "macos", feature = "cocoa-backend"),
            all(target_arch = "wasm32", feature = "web-backend"),
            all(not(target_arch = "wasm32"), feature = "tui-backend"),
        )))]
        eprintln!("log update failed: {err}");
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
    let tour = showcase_forms::controls_lab_tour();
    if matches!(showcase::mode_from_env(), showcase::Mode::List) {
        showcase::print_step_ids(&tour);
        return Ok(());
    }
    if matches!(showcase::mode_from_env(), showcase::Mode::Step(_)) {
        return platform_backend::run_app(
            "NativeGuiRsControlsLab",
            "Controls Lab",
            showcase::Showcased::from_env(showcase_forms::ShowcaseControlsLabApp::new(), tour),
        );
    }
    platform_backend::run_app(
        "NativeGuiRsControlsLab",
        "Controls Lab",
        ControlsLabApp::new(),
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
    eprintln!(
        "This example requires a native backend: Linux --features gtk-backend, Windows --features windows-backend, or macOS --features cocoa-backend"
    );
    Ok(())
}

#[cfg(test)]
mod layout_loop_tests {
    use super::*;
    use native_gui::backend::mock::MockBackend;

    #[test]
    fn window_resized_idempotent_and_selection_keeps_geometry() {
        let mut app = ControlsLabApp::new();
        let mut ui = Ui::new(MockBackend::default());
        let root = app.build(&mut ui).expect("build succeeds");
        let ids = app.ids.clone().expect("ids present");

        // Initial layout size is recorded.
        assert_eq!(app.last_layout_size, Some((960, 680)));
        assert_eq!(ui.widget(root).unwrap().size, Some((960, 680)));

        // Duplicate WindowResized with the same size is ignored without duplicate logging.
        let log_count_before = app.lab.log().len();
        app.update(
            &mut ui,
            UiEvent::WindowResized {
                widget_id: root,
                width: 960,
                height: 680,
            },
        )
        .expect("update succeeds");
        assert_eq!(app.lab.log().len(), log_count_before);

        // Selecting DataGrid preview
        let datagrid_idx = CATALOG
            .iter()
            .position(|entry| entry.kind == WidgetKind::DataGrid)
            .expect("DataGrid exists in catalog");
        app.update(
            &mut ui,
            UiEvent::SelectionChanged {
                widget_id: ids.entries,
                selected: Some(CATALOG[datagrid_idx].name.to_owned()),
                index: Some(datagrid_idx),
            },
        )
        .expect("selection succeeds");

        // The window size remains 960x680.
        assert_eq!(ui.widget(root).unwrap().size, Some((960, 680)));

        // Selecting Slider preview
        let slider_idx = CATALOG
            .iter()
            .position(|entry| entry.kind == WidgetKind::Slider)
            .expect("Slider exists in catalog");
        app.update(
            &mut ui,
            UiEvent::SelectionChanged {
                widget_id: ids.entries,
                selected: Some(CATALOG[slider_idx].name.to_owned()),
                index: Some(slider_idx),
            },
        )
        .expect("selection succeeds");

        // Window size remains 960x680; no resize expansion.
        assert_eq!(ui.widget(root).unwrap().size, Some((960, 680)));

        // Status label wrap mode is Word.
        assert_eq!(ui.widget(ids.status).unwrap().label_wrap, LabelWrap::Word);

        // Min sizes do not exceed window dimensions.
        let (status_min_w, _) = ui.backend().min_sizes[&ids.status];
        let (log_min_w, _) = ui.backend().min_sizes[&ids.log_label];
        assert!(status_min_w < 960);
        assert!(log_min_w < 960);
    }

    #[test]
    fn event_log_summary_is_bounded_in_length() {
        let mut app = ControlsLabApp::new();
        let mut ui = Ui::new(MockBackend::default());
        let _root = app.build(&mut ui).expect("build succeeds");
        let ids = app.ids.clone().expect("ids present");

        // Record a series of large events.
        for i in 0..15 {
            let event = UiEvent::SelectionChanged {
                widget_id: ids.entries,
                selected: Some(format!(
                    "Very long item description name entry #{i} in catalog"
                )),
                index: Some(i),
            };
            log_event(&mut ui, ids.log_label, &mut app.lab, &event);
        }

        let items = &ui.widget(ids.log_label).unwrap().data_list_items;
        assert_eq!(items.len(), 1);
        assert!(items[0].chars().count() <= 101);
    }

    #[test]
    fn radio_button_preview_creates_paired_group_demonstrating_mutual_exclusion() {
        let mut app = ControlsLabApp::new();
        let mut ui = Ui::new(MockBackend::default());
        let _root = app.build(&mut ui).expect("build succeeds");
        let ids = app.ids.clone().expect("ids present");

        let rb_idx = CATALOG
            .iter()
            .position(|entry| entry.kind == WidgetKind::RadioButton)
            .expect("RadioButton exists in catalog");

        app.update(
            &mut ui,
            UiEvent::SelectionChanged {
                widget_id: ids.entries,
                selected: Some(CATALOG[rb_idx].name.to_owned()),
                index: Some(rb_idx),
            },
        )
        .expect("selection succeeds");

        let preview_id = app.preview.expect("preview exists");
        let preview_widget = ui.widget(preview_id).expect("preview widget exists");
        assert_eq!(preview_widget.kind, WidgetKind::Container);

        let children: Vec<_> = ui
            .e2e_widget_specs()
            .filter(|s| s.parent == Some(preview_id))
            .collect();
        assert_eq!(
            children.len(),
            2,
            "radio group has 2 mutually exclusive options"
        );
        assert_eq!(children[0].kind, WidgetKind::RadioButton);
        assert_eq!(children[1].kind, WidgetKind::RadioButton);
        assert!(children[0].checked != children[1].checked);
    }
}
