#![cfg(all(target_os = "linux", feature = "gtk-backend"))]

use std::collections::HashMap;
use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

use gtk4 as gtk;
use gtk::prelude::*;

use crate::error::{GuiError, GuiResult};
use crate::{Backend, UiEvent, WidgetId, WidgetKind, WidgetSpec};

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

enum NativeWidget {
    Window(gtk::ApplicationWindow),
    Container(gtk::Box),
    Label(gtk::Label),
    Button(gtk::Button),
    TextInput(gtk::Entry),
    Checkbox(gtk::CheckButton),
    ComboBox(gtk::ComboBoxText),
    ProgressBar(gtk::ProgressBar),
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
        }
    }
}

pub struct GtkBackend {
    app: gtk::Application,
    widgets: HashMap<WidgetId, NativeWidget>,
    events: Rc<RefCell<VecDeque<UiEvent>>>,
}

impl GtkBackend {
    pub fn new(app_id: &str) -> Self {
        let app = gtk::Application::builder().application_id(app_id).build();
        app.connect_activate(|_| {});
        let _ = app.register(None::<&gtk::gio::Cancellable>);
        Self {
            app,
            widgets: HashMap::new(),
            events: Rc::new(RefCell::new(VecDeque::new())),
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
                win.set_default_size(640, 480);
                if let Some(title) = &spec.text {
                    win.set_title(Some(title));
                }
                let widget_id = spec.id;
                let events = Rc::clone(&events);
                win.connect_close_request(move |_| {
                    events
                        .borrow_mut()
                        .push_back(UiEvent::WindowClosed { widget_id });
                    gtk::glib::Propagation::Proceed
                });
                NativeWidget::Window(win)
            }
            WidgetKind::Container => NativeWidget::Container(gtk::Box::new(gtk::Orientation::Vertical, 6)),
            WidgetKind::Label => {
                NativeWidget::Label(gtk::Label::new(spec.text.as_deref()))
            }
            WidgetKind::Button => {
                let label = spec.text.clone().unwrap_or_else(|| "Button".to_owned());
                let button = gtk::Button::with_label(&label);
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
        };

        self.widgets.insert(spec.id, native);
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
            NativeWidget::ComboBox(_) | NativeWidget::ProgressBar(_) | NativeWidget::Container(_) => {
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
