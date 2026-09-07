use crate::WidgetId;
use crate::{MenuId, MenuItemId};

#[derive(Debug, Clone, PartialEq)]
pub enum UiEvent {
    Clicked { widget_id: WidgetId },
    Toggled { widget_id: WidgetId, checked: bool },
    TextChanged { widget_id: WidgetId, text: String },
    SelectionChanged {
        widget_id: WidgetId,
        selected: Option<String>,
        /// Position of the selection within the widget (list/combo/tab),
        /// when the backend can report it. Prefer this over matching by
        /// `selected` text, which is not unique.
        index: Option<usize>,
    },
    /// Multi-select list/tree widgets report their selection set by row index.
    MultiSelectionChanged {
        widget_id: WidgetId,
        indices: Vec<usize>,
    },
    TextSubmitted { widget_id: WidgetId, text: String },
    ValueChanged { widget_id: WidgetId, value: i32 },
    DateChanged { widget_id: WidgetId, iso_date: String },
    LinkActivated { widget_id: WidgetId, url: String },
    ProgressChanged { widget_id: WidgetId, value: f64 },
    MenuItemSelected { menu_id: MenuId, item_id: MenuItemId },
    WindowResized { widget_id: WidgetId, width: i32, height: i32 },
    WindowClosed { widget_id: WidgetId },
}