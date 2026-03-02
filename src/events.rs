use crate::WidgetId;
use crate::{MenuId, MenuItemId};

#[derive(Debug, Clone, PartialEq)]
pub enum UiEvent {
    Clicked { widget_id: WidgetId },
    Toggled { widget_id: WidgetId, checked: bool },
    TextChanged { widget_id: WidgetId, text: String },
    SelectionChanged { widget_id: WidgetId, selected: Option<String> },
    ProgressChanged { widget_id: WidgetId, value: f64 },
    MenuItemSelected { menu_id: MenuId, item_id: MenuItemId },
    WindowResized { widget_id: WidgetId, width: i32, height: i32 },
    WindowClosed { widget_id: WidgetId },
}