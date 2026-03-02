#![cfg(all(target_os = "linux", feature = "gtk-backend"))]

use std::collections::HashMap;
use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

use gtk4 as gtk;
use gtk::prelude::*;

use crate::error::{GuiError, GuiResult};
use crate::{
    Backend,
    Color,
    ContainerDirection,
    MenuId,
    MenuItemId,
    UiEvent,
    WidgetId,
    WidgetKind,
    WidgetSpec,
};

fn gtk_orientation(direction: ContainerDirection) -> gtk::Orientation {
    match direction {
        ContainerDirection::Vertical => gtk::Orientation::Vertical,
        ContainerDirection::Horizontal => gtk::Orientation::Horizontal,
    }
}

fn parse_progress_fraction(spec: &WidgetSpec) -> f64 {
    let Some(text) = &spec.text else {
        return 0.0;
    };

    let trimmed = text.trim();
    if trimmed.is_empty() {
        return 0.0;
    }

    if let Some(percent) = trimmed.strip_suffix('%') {
        if let Ok(value) = percent.trim().parse::<f64>() {
            return (value / 100.0).clamp(0.0, 1.0);
        }
        return 0.0;
    }

    if let Ok(value) = trimmed.parse::<f64>() {
        if value > 1.0 {
            return (value / 100.0).clamp(0.0, 1.0);
        }
        return value.clamp(0.0, 1.0);
    }

    0.0
}

fn combo_box_options(spec: &WidgetSpec) -> Vec<String> {
    if let Some(text) = &spec.text {
        let items: Vec<String> = text
            .split('|')
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(ToOwned::to_owned)
            .collect();

        if !items.is_empty() {
            return items;
        }
    }

    vec![
        "Option 1".to_owned(),
        "Option 2".to_owned(),
        "Option 3".to_owned(),
    ]
}

fn data_list_items(spec: &WidgetSpec) -> Vec<String> {
    if !spec.data_list_items.is_empty() {
        return spec.data_list_items.clone();
    }

    if let Some(text) = &spec.text {
        let items: Vec<String> = text
            .lines()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(ToOwned::to_owned)
            .collect();
        if !items.is_empty() {
            return items;
        }
    }

    Vec::new()
}

fn set_data_list_widget_items(list: &gtk::ListBox, items: &[String]) {
    while let Some(child) = list.first_child() {
        list.remove(&child);
    }

    for item in items {
        let label = gtk::Label::new(Some(item));
        label.set_xalign(0.0);
        list.append(&label);
    }
}

fn serialize_data_grid_rows(rows: &[Vec<String>]) -> String {
    rows
        .iter()
        .map(|row| row.join("\t"))
        .collect::<Vec<String>>()
        .join("\n")
}

fn to_gtk_accelerator(shortcut: &str) -> Option<String> {
    let mut primary = false;
    let mut shift = false;
    let mut alt = false;
    let mut key: Option<String> = None;

    for token in shortcut.split('+').map(str::trim).filter(|value| !value.is_empty()) {
        match token.to_ascii_lowercase().as_str() {
            "ctrl" | "control" | "cmd" | "command" => primary = true,
            "shift" => shift = true,
            "alt" | "option" => alt = true,
            other => {
                let parsed = match other {
                    "enter" | "return" => "Return".to_owned(),
                    "esc" | "escape" => "Escape".to_owned(),
                    "tab" => "Tab".to_owned(),
                    "space" => "space".to_owned(),
                    "del" | "delete" => "Delete".to_owned(),
                    _ if other.len() == 1 => other.to_ascii_uppercase(),
                    _ => {
                        let upper = other.to_ascii_uppercase();
                        if let Some(number) = upper.strip_prefix('F') {
                            if let Ok(value) = number.parse::<u8>() {
                                if (1..=24).contains(&value) {
                                    upper
                                } else {
                                    return None;
                                }
                            } else {
                                return None;
                            }
                        } else {
                            return None;
                        }
                    }
                };
                key = Some(parsed);
            }
        }
    }

    let key = key?;
    let mut accel = String::new();
    if primary {
        accel.push_str("<Primary>");
    }
    if shift {
        accel.push_str("<Shift>");
    }
    if alt {
        accel.push_str("<Alt>");
    }
    accel.push_str(&key);
    Some(accel)
}

fn set_data_grid_widget_rows(grid: &gtk::TextView, rows: &[Vec<String>]) {
    let text = serialize_data_grid_rows(rows);
    let buffer = grid.buffer();
    buffer.set_text(&text);
}

fn css_class_for_widget(widget_id: WidgetId) -> String {
    format!("ngrs-bg-{}", widget_id.0)
}

fn apply_widget_background_color(
    widget: &gtk::Widget,
    widget_id: WidgetId,
    color: Color,
    css_providers: &mut Vec<gtk::CssProvider>,
) -> GuiResult<()> {
    let class = css_class_for_widget(widget_id);
    let css = format!(
        ".{class}, .{class} > * {{ background-color: rgb({r}, {g}, {b}); background-image: none; }}",
        r = color.r,
        g = color.g,
        b = color.b,
    );

    let provider = gtk::CssProvider::new();
    provider.load_from_data(&css);

    let Some(display) = gtk::gdk::Display::default() else {
        return Err(GuiError::Backend("No default GTK display available".to_owned()));
    };

    gtk::style_context_add_provider_for_display(
        &display,
        &provider,
        gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );

    widget.add_css_class(&class);
    css_providers.push(provider);
    Ok(())
}

fn apply_widget_position(widget: &NativeWidget, x: i32, y: i32) {
    match widget {
        NativeWidget::Window(_) => {}
        _ => {
            let native = widget.widget();
            native.set_halign(gtk::Align::Start);
            native.set_valign(gtk::Align::Start);
            native.set_margin_start(x.max(0));
            native.set_margin_top(y.max(0));
        }
    }
}

enum NativeWidget {
    Window(gtk::ApplicationWindow),
    Container(gtk::Box),
    Label(gtk::Label),
    Button(gtk::Button),
    TextInput(gtk::Entry),
    Checkbox(gtk::CheckButton),
    ComboBox(gtk::ComboBoxText),
    ProgressBar(gtk::ProgressBar),
    DataList(gtk::ListBox),
    DataGrid(gtk::TextView),
}

struct NativeMenu {
    items: gtk::gio::Menu,
    bar: gtk::PopoverMenuBar,
}

impl NativeWidget {
    fn widget(&self) -> &gtk::Widget {
        match self {
            NativeWidget::Window(value) => value.upcast_ref(),
            NativeWidget::Container(value) => value.upcast_ref(),
            NativeWidget::Label(value) => value.upcast_ref(),
            NativeWidget::Button(value) => value.upcast_ref(),
            NativeWidget::TextInput(value) => value.upcast_ref(),
            NativeWidget::Checkbox(value) => value.upcast_ref(),
            NativeWidget::ComboBox(value) => value.upcast_ref(),
            NativeWidget::ProgressBar(value) => value.upcast_ref(),
            NativeWidget::DataList(value) => value.upcast_ref(),
            NativeWidget::DataGrid(value) => value.upcast_ref(),
        }
    }
}

pub struct GtkBackend {
    app: gtk::Application,
    widgets: HashMap<WidgetId, NativeWidget>,
    menus: HashMap<MenuId, NativeMenu>,
    events: Rc<RefCell<VecDeque<UiEvent>>>,
    css_providers: Vec<gtk::CssProvider>,
}

impl GtkBackend {
    pub fn new(app_id: &str) -> Self {
        let app = gtk::Application::builder().application_id(app_id).build();
        app.connect_activate(|_| {});
        let _ = app.register(None::<&gtk::gio::Cancellable>);
        Self {
            app,
            widgets: HashMap::new(),
            menus: HashMap::new(),
            events: Rc::new(RefCell::new(VecDeque::new())),
            css_providers: Vec::new(),
        }
    }

    pub fn run(self) {
        self.app.run();
    }
}

impl Backend for GtkBackend {
    fn create_widget(&mut self, spec: &WidgetSpec) -> GuiResult<()> {
        let events = Rc::clone(&self.events);
        let native = match spec.kind {
            WidgetKind::Window => {
                let win = gtk::ApplicationWindow::new(&self.app);
                let (width, height) = spec.size.unwrap_or((640, 480));
                win.set_default_size(width, height);
                if let Some(title) = &spec.text {
                    win.set_title(Some(title));
                }
                let widget_id = spec.id;
                let close_events = Rc::clone(&events);
                win.connect_close_request(move |_| {
                    close_events
                        .borrow_mut()
                        .push_back(UiEvent::WindowClosed { widget_id });
                    gtk::glib::Propagation::Proceed
                });
                let widget_id = spec.id;
                let width_events = Rc::clone(&events);
                win.connect_notify_local(Some("width"), move |value, _| {
                    width_events.borrow_mut().push_back(UiEvent::WindowResized {
                        widget_id,
                        width: value.width(),
                        height: value.height(),
                    });
                });
                let widget_id = spec.id;
                let height_events = Rc::clone(&events);
                win.connect_notify_local(Some("height"), move |value, _| {
                    height_events.borrow_mut().push_back(UiEvent::WindowResized {
                        widget_id,
                        width: value.width(),
                        height: value.height(),
                    });
                });
                NativeWidget::Window(win)
            }
            WidgetKind::Container => {
                let direction = spec
                    .container_direction
                    .unwrap_or(ContainerDirection::Vertical);
                NativeWidget::Container(gtk::Box::new(gtk_orientation(direction), 6))
            }
            WidgetKind::Label => {
                NativeWidget::Label(gtk::Label::new(spec.text.as_deref()))
            }
            WidgetKind::Button => {
                let label = spec.text.clone().unwrap_or_else(|| "Button".to_owned());
                let button = gtk::Button::with_label(&label);
                let (width, height) = spec.size.unwrap_or((72, 48));
                button.set_size_request(width, height);
                let widget_id = spec.id;
                let events = Rc::clone(&events);
                button.connect_clicked(move |_| {
                    events
                        .borrow_mut()
                        .push_back(UiEvent::Clicked { widget_id });
                });
                NativeWidget::Button(button)
            }
            WidgetKind::TextInput => {
                let entry = gtk::Entry::new();
                if let Some(text) = &spec.text {
                    entry.set_text(text);
                }
                let widget_id = spec.id;
                let events = Rc::clone(&events);
                entry.connect_changed(move |value| {
                    events.borrow_mut().push_back(UiEvent::TextChanged {
                        widget_id,
                        text: value.text().to_string(),
                    });
                });
                NativeWidget::TextInput(entry)
            }
            WidgetKind::Checkbox => {
                let label = spec.text.clone().unwrap_or_else(|| "Checkbox".to_owned());
                let check = gtk::CheckButton::with_label(&label);
                let widget_id = spec.id;
                let events = Rc::clone(&events);
                check.connect_toggled(move |value| {
                    events.borrow_mut().push_back(UiEvent::Toggled {
                        widget_id,
                        checked: value.is_active(),
                    });
                });
                NativeWidget::Checkbox(check)
            }
            WidgetKind::ComboBox => {
                let combo_box = gtk::ComboBoxText::new();
                for item in combo_box_options(spec) {
                    combo_box.append_text(&item);
                }
                combo_box.set_active(Some(0));
                let widget_id = spec.id;
                let events = Rc::clone(&events);
                combo_box.connect_changed(move |value| {
                    events.borrow_mut().push_back(UiEvent::SelectionChanged {
                        widget_id,
                        selected: value.active_text().map(|text| text.to_string()),
                    });
                });
                NativeWidget::ComboBox(combo_box)
            }
            WidgetKind::ProgressBar => {
                let progress_bar = gtk::ProgressBar::new();
                progress_bar.set_fraction(parse_progress_fraction(spec));
                NativeWidget::ProgressBar(progress_bar)
            }
            WidgetKind::DataList => {
                let list = gtk::ListBox::new();
                list.set_selection_mode(gtk::SelectionMode::Single);
                let items = data_list_items(spec);
                set_data_list_widget_items(&list, &items);

                let widget_id = spec.id;
                let events = Rc::clone(&events);
                list.connect_row_selected(move |_, row| {
                    let selected = row
                        .and_then(|value| value.child())
                        .and_then(|child| child.downcast::<gtk::Label>().ok())
                        .map(|label| label.text().to_string());
                    events.borrow_mut().push_back(UiEvent::SelectionChanged {
                        widget_id,
                        selected,
                    });
                });

                NativeWidget::DataList(list)
            }
            WidgetKind::DataGrid => {
                let grid = gtk::TextView::new();
                grid.set_editable(false);
                grid.set_cursor_visible(false);
                grid.set_monospace(true);
                set_data_grid_widget_rows(&grid, &spec.data_grid_rows);
                NativeWidget::DataGrid(grid)
            }
        };

        if let Some(color) = spec.background_color {
            apply_widget_background_color(native.widget(), spec.id, color, &mut self.css_providers)?;
        }

        if let Some((x, y)) = spec.position {
            apply_widget_position(&native, x, y);
        }

        self.widgets.insert(spec.id, native);
        Ok(())
    }

    fn create_menu(&mut self, menu_id: MenuId) -> GuiResult<()> {
        let root = gtk::gio::Menu::new();
        let items = gtk::gio::Menu::new();
        root.append_submenu(Some("Menu"), &items);
        let bar = gtk::PopoverMenuBar::from_model(Some(&root));
        self.menus.insert(menu_id, NativeMenu { items, bar });
        Ok(())
    }

    fn create_menu_item(
        &mut self,
        menu_id: MenuId,
        item_id: MenuItemId,
        text: &str,
        shortcut: Option<&str>,
    ) -> GuiResult<()> {
        let Some(menu) = self.menus.get_mut(&menu_id) else {
            return Err(GuiError::Backend(format!("Menu not found: {}", menu_id.0)));
        };

        let action_name = format!("menu_{}_{}", menu_id.0, item_id.0);
        let detailed = format!("app.{action_name}");
        menu.items.append(Some(text), Some(&detailed));

        let action = gtk::gio::SimpleAction::new(&action_name, None);
        let events = Rc::clone(&self.events);
        action.connect_activate(move |_, _| {
            events.borrow_mut().push_back(UiEvent::MenuItemSelected {
                menu_id,
                item_id,
            });
        });
        self.app.add_action(&action);

        if let Some(value) = shortcut {
            let Some(accel) = to_gtk_accelerator(value) else {
                return Err(GuiError::Backend(format!(
                    "Invalid shortcut format: {value}"
                )));
            };
            self.app.set_accels_for_action(&detailed, &[accel.as_str()]);
        }

        Ok(())
    }

    fn attach_menu_to_window(&mut self, window_id: WidgetId, menu_id: MenuId) -> GuiResult<()> {
        let Some(NativeWidget::Window(window)) = self.widgets.get(&window_id) else {
            return Err(GuiError::WidgetNotFound(window_id.0));
        };
        let Some(menu) = self.menus.get(&menu_id) else {
            return Err(GuiError::Backend(format!("Menu not found: {}", menu_id.0)));
        };

        let layout = gtk::Box::new(gtk::Orientation::Vertical, 0);
        layout.append(&menu.bar);
        if let Some(child) = window.child() {
            window.set_child(None::<&gtk::Widget>);
            layout.append(&child);
        }
        window.set_child(Some(&layout));
        Ok(())
    }

    fn set_text(&mut self, widget_id: WidgetId, text: &str) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        match widget {
            NativeWidget::Window(value) => value.set_title(Some(text)),
            NativeWidget::Label(value) => value.set_label(text),
            NativeWidget::Button(value) => value.set_label(text),
            NativeWidget::TextInput(value) => value.set_text(text),
            NativeWidget::Checkbox(value) => value.set_label(Some(text)),
            NativeWidget::ComboBox(_)
            | NativeWidget::ProgressBar(_)
            | NativeWidget::Container(_)
            | NativeWidget::DataList(_)
            | NativeWidget::DataGrid(_) => {
                return Err(GuiError::UnsupportedWidget("set_text"));
            }
        }

        Ok(())
    }

    fn set_checked(&mut self, widget_id: WidgetId, checked: bool) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        if let NativeWidget::Checkbox(value) = widget {
            value.set_active(checked);
            return Ok(());
        }

        Err(GuiError::UnsupportedWidget("set_checked"))
    }

    fn set_size(&mut self, widget_id: WidgetId, width: i32, height: i32) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        if let NativeWidget::Window(value) = widget {
            value.set_default_size(width, height);
            return Ok(());
        }

        widget.widget().set_size_request(width, height);
        Ok(())
    }

    fn set_data_list_items(&mut self, widget_id: WidgetId, items: &[String]) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        if let NativeWidget::DataList(list) = widget {
            set_data_list_widget_items(list, items);
            return Ok(());
        }

        Err(GuiError::UnsupportedWidget("set_data_list_items"))
    }

    fn set_data_grid_rows(&mut self, widget_id: WidgetId, rows: &[Vec<String>]) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        if let NativeWidget::DataGrid(grid) = widget {
            set_data_grid_widget_rows(grid, rows);
            return Ok(());
        }

        Err(GuiError::UnsupportedWidget("set_data_grid_rows"))
    }

    fn set_position(&mut self, widget_id: WidgetId, x: i32, y: i32) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        apply_widget_position(widget, x, y);
        Ok(())
    }

    fn set_background_color(&mut self, widget_id: WidgetId, color: Color) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        apply_widget_background_color(widget.widget(), widget_id, color, &mut self.css_providers)
    }

    fn set_container_direction(
        &mut self,
        widget_id: WidgetId,
        direction: ContainerDirection,
    ) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        if let NativeWidget::Container(container) = widget {
            container.set_orientation(gtk_orientation(direction));
            return Ok(());
        }

        Err(GuiError::UnsupportedWidget("set_container_direction"))
    }

    fn add_child(&mut self, parent: WidgetId, child: WidgetId) -> GuiResult<()> {
        let Some(parent_widget) = self.widgets.get(&parent) else {
            return Err(GuiError::WidgetNotFound(parent.0));
        };
        let Some(child_widget) = self.widgets.get(&child) else {
            return Err(GuiError::WidgetNotFound(child.0));
        };

        match parent_widget {
            NativeWidget::Window(window) => {
                window.set_child(Some(child_widget.widget()));
                Ok(())
            }
            NativeWidget::Container(container) => {
                container.append(child_widget.widget());
                Ok(())
            }
            _ => Err(GuiError::InvalidParentChild {
                parent: parent.0,
                child: child.0,
            }),
        }
    }

    fn show(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        match widget {
            NativeWidget::Window(value) => value.present(),
            _ => widget.widget().set_visible(true),
        }

        Ok(())
    }

    fn poll_event(&mut self) -> GuiResult<Option<UiEvent>> {
        let context = gtk::glib::MainContext::default();
        while context.pending() {
            context.iteration(false);
        }
        Ok(self.events.borrow_mut().pop_front())
    }
}
