#![cfg(all(target_os = "linux", feature = "gtk-backend"))]

use std::collections::HashMap;

use gtk4 as gtk;
use gtk::prelude::*;

use crate::error::{GuiError, GuiResult};
use crate::{Backend, WidgetId, WidgetKind, WidgetSpec};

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
}

impl GtkBackend {
    pub fn new(app_id: &str) -> Self {
        let app = gtk::Application::builder().application_id(app_id).build();
        Self {
            app,
            widgets: HashMap::new(),
        }
    }

    pub fn run(self) {
        self.app.run();
    }
}

impl Backend for GtkBackend {
    fn create_widget(&mut self, spec: &WidgetSpec) -> GuiResult<()> {
        let native = match spec.kind {
            WidgetKind::Window => {
                let win = gtk::ApplicationWindow::new(&self.app);
                if let Some(title) = &spec.text {
                    win.set_title(Some(title));
                }
                NativeWidget::Window(win)
            }
            WidgetKind::Container => NativeWidget::Container(gtk::Box::new(gtk::Orientation::Vertical, 6)),
            WidgetKind::Label => {
                NativeWidget::Label(gtk::Label::new(spec.text.as_deref()))
            }
            WidgetKind::Button => {
                let label = spec.text.clone().unwrap_or_else(|| "Button".to_owned());
                NativeWidget::Button(gtk::Button::with_label(&label))
            }
            WidgetKind::TextInput => {
                let entry = gtk::Entry::new();
                if let Some(text) = &spec.text {
                    entry.set_text(text);
                }
                NativeWidget::TextInput(entry)
            }
            WidgetKind::Checkbox => {
                let label = spec.text.clone().unwrap_or_else(|| "Checkbox".to_owned());
                NativeWidget::Checkbox(gtk::CheckButton::with_label(&label))
            }
            WidgetKind::ComboBox => NativeWidget::ComboBox(gtk::ComboBoxText::new()),
            WidgetKind::ProgressBar => NativeWidget::ProgressBar(gtk::ProgressBar::new()),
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
}
