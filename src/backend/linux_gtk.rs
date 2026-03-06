#![cfg(all(target_os = "linux", feature = "gtk-backend"))]

use std::collections::HashMap;
use std::cell::RefCell;
use std::collections::VecDeque;
use std::os::raw::{c_int, c_uint, c_ulong, c_void};
use std::rc::Rc;

use gtk4 as gtk;
use gtk::prelude::*;
use gtk::glib::translate::ToGlibPtr;

use crate::error::{GuiError, GuiResult};
use crate::{
    Backend,
    Color,
    ContainerDirection,
    MenuId,
    MenuItemId,
    UiEvent,
    VulkanCanvasHandle,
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

fn set_container_scroll_policy(container: &NativeContainer, vertical: bool, horizontal: bool) {
    let v_policy = if vertical {
        gtk::PolicyType::Automatic
    } else {
        gtk::PolicyType::Never
    };
    let h_policy = if horizontal {
        gtk::PolicyType::Automatic
    } else {
        gtk::PolicyType::Never
    };
    container.scroller.set_policy(h_policy, v_policy);
}

struct NativeContainer {
    scroller: gtk::ScrolledWindow,
    content: gtk::Box,
}

#[derive(Clone, Copy)]
struct X11ChildWindow {
    display: usize,
    window: u64,
}

struct NativeVulkanCanvas {
    area: gtk::DrawingArea,
    x11_child: Rc<RefCell<Option<X11ChildWindow>>>,
}

#[link(name = "X11")]
unsafe extern "C" {
    fn XCreateSimpleWindow(
        display: *mut c_void,
        parent: c_ulong,
        x: c_int,
        y: c_int,
        width: c_uint,
        height: c_uint,
        border_width: c_uint,
        border: c_ulong,
        background: c_ulong,
    ) -> c_ulong;
    fn XMapWindow(display: *mut c_void, window: c_ulong) -> c_int;
    fn XMoveResizeWindow(
        display: *mut c_void,
        window: c_ulong,
        x: c_int,
        y: c_int,
        width: c_uint,
        height: c_uint,
    ) -> c_int;
    fn XFlush(display: *mut c_void) -> c_int;
}

fn move_resize_x11_child_window(
    area: &gtk::DrawingArea,
    root_window: &gtk::Window,
    x11_child: X11ChildWindow,
) {
    let allocation = area.allocation();
    let width = allocation.width().max(1) as c_uint;
    let height = allocation.height().max(1) as c_uint;
    let (x, y) = area
        .translate_coordinates(root_window, 0.0, 0.0)
        .unwrap_or((0.0, 0.0));

    unsafe {
        XMoveResizeWindow(
            x11_child.display as *mut c_void,
            x11_child.window as c_ulong,
            x.round() as c_int,
            y.round() as c_int,
            width,
            height,
        );
        XFlush(x11_child.display as *mut c_void);
    }
}

enum NativeWidget {
    Window(gtk::ApplicationWindow),
    Container(NativeContainer),
    Label(gtk::Label),
    Button(gtk::Button),
    TextInput(gtk::Entry),
    TextArea(gtk::TextView),
    VulkanCanvas(NativeVulkanCanvas),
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
            NativeWidget::Container(value) => value.scroller.upcast_ref(),
            NativeWidget::Label(value) => value.upcast_ref(),
            NativeWidget::Button(value) => value.upcast_ref(),
            NativeWidget::TextInput(value) => value.upcast_ref(),
            NativeWidget::TextArea(value) => value.upcast_ref(),
            NativeWidget::VulkanCanvas(value) => value.area.upcast_ref(),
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
                let content = gtk::Box::new(gtk_orientation(direction), 6);
                let scroller = gtk::ScrolledWindow::new();
                scroller.set_child(Some(&content));
                let container = NativeContainer { scroller, content };
                set_container_scroll_policy(
                    &container,
                    spec.container_scroll_vertical,
                    spec.container_scroll_horizontal,
                );
                NativeWidget::Container(container)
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
            WidgetKind::TextArea => {
                let text_area = gtk::TextView::new();
                text_area.set_wrap_mode(gtk::WrapMode::WordChar);
                if let Some(text) = &spec.text {
                    text_area.buffer().set_text(text);
                }
                let widget_id = spec.id;
                let events = Rc::clone(&events);
                text_area.buffer().connect_changed(move |buffer| {
                    let start = buffer.start_iter();
                    let end = buffer.end_iter();
                    events.borrow_mut().push_back(UiEvent::TextChanged {
                        widget_id,
                        text: buffer.text(&start, &end, true).to_string(),
                    });
                });
                NativeWidget::TextArea(text_area)
            }
            WidgetKind::VulkanCanvas => {
                let canvas = gtk::DrawingArea::new();
                let (width, height) = spec.size.unwrap_or((640, 360));
                canvas.set_size_request(width, height);
                let x11_child = Rc::new(RefCell::new(None));
                let resize_child = Rc::clone(&x11_child);
                canvas.connect_resize(move |area, _, _| {
                    let Some(child_window) = *resize_child.borrow() else {
                        return;
                    };
                    let Some(root) = area.root() else {
                        return;
                    };
                    let Ok(root_window) = root.downcast::<gtk::Window>() else {
                        return;
                    };
                    move_resize_x11_child_window(area, &root_window, child_window);
                });

                NativeWidget::VulkanCanvas(NativeVulkanCanvas {
                    area: canvas,
                    x11_child,
                })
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
            NativeWidget::TextArea(value) => value.buffer().set_text(text),
            NativeWidget::Checkbox(value) => value.set_label(Some(text)),
            NativeWidget::ComboBox(_)
            | NativeWidget::ProgressBar(_)
            | NativeWidget::Container(_)
            | NativeWidget::VulkanCanvas(_)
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
            container.content.set_orientation(gtk_orientation(direction));
            return Ok(());
        }

        Err(GuiError::UnsupportedWidget("set_container_direction"))
    }

    fn set_container_scroll(
        &mut self,
        widget_id: WidgetId,
        vertical: bool,
        horizontal: bool,
    ) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        if let NativeWidget::Container(container) = widget {
            set_container_scroll_policy(container, vertical, horizontal);
            return Ok(());
        }

        Err(GuiError::UnsupportedWidget("set_container_scroll"))
    }

    fn draw_demo_cube(&mut self, widget_id: WidgetId) -> GuiResult<()> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        if !matches!(widget, NativeWidget::VulkanCanvas(_)) {
            return Err(GuiError::UnsupportedWidget("draw_demo_cube"));
        }

        Err(GuiError::Backend(
            "Built-in GTK cube renderer removed; use Vulkan renderer code in the example".to_owned(),
        ))
    }

    fn get_vulkan_canvas_handle(&self, widget_id: WidgetId) -> GuiResult<VulkanCanvasHandle> {
        let Some(widget) = self.widgets.get(&widget_id) else {
            return Err(GuiError::WidgetNotFound(widget_id.0));
        };

        if let NativeWidget::VulkanCanvas(canvas) = widget {
            let Some(root) = canvas.area.root() else {
                return Err(GuiError::Backend(
                    "VulkanCanvas root window is not available yet".to_owned(),
                ));
            };
            let Ok(root_window) = root.downcast::<gtk::Window>() else {
                return Err(GuiError::Backend(
                    "VulkanCanvas root is not a GTK window".to_owned(),
                ));
            };
            let Some(surface) = root_window.surface() else {
                return Err(GuiError::Backend(
                    "GTK surface is not available yet; call after showing window".to_owned(),
                ));
            };

            if let Ok(wayland_surface) = surface.clone().downcast::<gdk4_wayland::WaylandSurface>() {
                let wayland_display = wayland_surface.display();
                let Ok(wayland_display) = wayland_display.downcast::<gdk4_wayland::WaylandDisplay>() else {
                    return Err(GuiError::Backend("Failed to access Wayland display".to_owned()));
                };

                let wl_surface = unsafe {
                    gdk4_wayland::ffi::gdk_wayland_surface_get_wl_surface(
                        wayland_surface.to_glib_none().0,
                    )
                };
                let wl_display = unsafe {
                    gdk4_wayland::ffi::gdk_wayland_display_get_wl_display(
                        wayland_display.to_glib_none().0,
                    )
                };
                if wl_surface.is_null() || wl_display.is_null() {
                    return Err(GuiError::Backend(
                        "Wayland native handles are not available yet".to_owned(),
                    ));
                }

                return Ok(VulkanCanvasHandle::Wayland {
                    surface: wl_surface as usize,
                    display: wl_display as usize,
                });
            }

            if let Ok(x11_surface) = surface.clone().downcast::<gdk4_x11::X11Surface>() {
                let x11_display = x11_surface.display();
                let Ok(x11_display) = x11_display.downcast::<gdk4_x11::X11Display>() else {
                    return Err(GuiError::Backend("Failed to access X11 display".to_owned()));
                };

                let xdisplay = unsafe {
                    gdk4_x11::ffi::gdk_x11_display_get_xdisplay(x11_display.to_glib_none().0)
                };
                if xdisplay.is_null() {
                    return Err(GuiError::Backend(
                        "X11 display pointer is not available yet".to_owned(),
                    ));
                }

                if let Some(existing_child) = *canvas.x11_child.borrow() {
                    move_resize_x11_child_window(&canvas.area, &root_window, existing_child);
                    return Ok(VulkanCanvasHandle::X11 {
                        window: existing_child.window,
                        display: existing_child.display,
                    });
                }

                let allocation = canvas.area.allocation();
                let width = allocation.width().max(1) as c_uint;
                let height = allocation.height().max(1) as c_uint;
                let (x, y) = canvas
                    .area
                    .translate_coordinates(&root_window, 0.0, 0.0)
                    .unwrap_or((0.0, 0.0));

                let child_window = unsafe {
                    XCreateSimpleWindow(
                        xdisplay as *mut c_void,
                        x11_surface.xid() as c_ulong,
                        x.round() as c_int,
                        y.round() as c_int,
                        width,
                        height,
                        0,
                        0,
                        0,
                    )
                };

                if child_window == 0 {
                    return Err(GuiError::Backend(
                        "Failed to create X11 child window for Vulkan canvas".to_owned(),
                    ));
                }

                unsafe {
                    XMapWindow(xdisplay as *mut c_void, child_window);
                    XFlush(xdisplay as *mut c_void);
                }

                let child = X11ChildWindow {
                    display: xdisplay as usize,
                    window: child_window as u64,
                };
                *canvas.x11_child.borrow_mut() = Some(child);
                move_resize_x11_child_window(&canvas.area, &root_window, child);

                return Ok(VulkanCanvasHandle::X11 {
                    window: child.window,
                    display: child.display,
                });
            }

            return Err(GuiError::Backend(
                "Unsupported GTK display backend for VulkanCanvas handle extraction".to_owned(),
            ));
        }

        Err(GuiError::UnsupportedWidget("get_vulkan_canvas_handle"))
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
                container.content.append(child_widget.widget());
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
